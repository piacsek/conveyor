# Phase 78: open k9s on an environment's pods from the Deployed column

## Context

Issue #152. Deployed is the one column whose `S` offers nothing: `StageView::menu` falls back
to `S manages My PRs, Merge queue and Main builds`. Looking deeper at an environment means
leaving conveyor and typing the context and namespace that conveyor already holds in its config.
This phase gives Deployed a popup with one action, `k  open in k9s`, which hands the terminal to
k9s on that environment's pods and takes it back when k9s quits.

## Verified facts (2026-12-01, at `25c47d1`)

- `DeployEnv` (`src/config.rs`) holds `name`, `fetcher`, `context`, `namespace` and
  `deployment`, under `[[repo.deploy]]` (one `system` per tab) and `[[repo.deploy.env]]`.
- A `Deployment` row (`src/model/deployed.rs`) keeps them only as one display string:
  `target: format!("{} / {} / {}", env.context, env.namespace, env.deployment)`
  (`src/sources/fetch.rs`). It has no `key()`, which `Menu::subject` needs.
- `StageView::menu` has a default body returning that error; `prs.rs`, `queue.rs` and
  `builds.rs` override it, Deployed does not. `tests/manage/popup.rs` pins the message.
- `main.rs` enters the terminal with `ratatui::init()` and leaves it with `ratatui::restore()`.
  Nothing suspends it today: every action runs on a worker thread and returns an `Input`.
- The events thread (`src/events.rs`, `forward_until_stopped`) calls `event::poll` with a
  250 ms deadline in a loop, so it would read k9s's keystrokes if left running.
- k9s v0.51.0: `--context <name>`, `-n/--namespace <ns>`, `-c/--command <resource>`
  (`-c pods` opens the pods view).

## Decided before code

- Full screen in the same terminal. No tmux pane, no new window (a later config switch may add
  tmux).
- Reached from the `S` popup only; no direct key. No confirm: opening k9s writes nothing.
- The popup title is `Manage <env>`; its one offer is `k  open in k9s`.
- `k9s --context <context> --namespace <namespace> --command pods`. An empty `context` or
  `namespace` in the config leaves its flag out, so k9s falls back to the kubeconfig's current
  one, the same way `kubectl` does for the fetch.
- No new config key: the binary is `k9s` on `PATH`.
- `--demo` refuses, like `DemoOpener`: the footer says `demo: k9s is not run`.
- `StageView::menu` loses its default body once all four stages implement it (dead code rule);
  the `S manages …` message goes with it.

## Design

1. The row carries `context` and `namespace` (set in `fetch.rs` next to `target`, before any
   kubectl answer, so a row with its own error has them too). Its row key already exists (the
   environment name, `column.rs`), which `Menu::subject` uses.
2. `DeployedStage::menu` returns the popup; the offer is `Choice::K9s(K9sTarget { context,
   namespace })`. Choosing it returns `Action::K9s(target)`: no worker, since `run()` owns the
   terminal.
3. `Opener` gains `k9s(&self, &K9sTarget) -> io::Result<()>`, beside `open` and `copy`: the
   same OS seam, already passed to `run()`, so no new parameter. `run()` calls it, puts an error
   in the footer, then `terminal.clear()` so the next draw repaints everything. Tests use
   `FakeOpener`, which records the target; `DemoOpener` refuses.
4. `SystemOpener::k9s`: pause the events gate, `ratatui::try_restore()`, save the cooked
   terminal mode (`stty -g`), run k9s with the terminal inherited (spawned under
   `sources::spawning()`, like every long-lived child), put the saved mode back (k9s killed in
   raw mode would otherwise become the "original" mode that conveyor's last restore returns to),
   then enable raw mode and enter the alternate screen again through
   crossterm (not `ratatui::init()`: it stacks a panic hook that restores the terminal, which
   would undo `crash.rs` leaving the terminal alone on a worker's caught panic), release the gate.
   Every step back is attempted and the first error is reported.
   Spawning and judging the exit status is `open::run_k9s(program, target)`, testable without a
   terminal; the handover itself is proved by an e2e test under tmux.
5. The events gate: `events::TERMINAL`, a `Gate` (a pause flag and a reading flag under one
   mutex and condvar), and `events::Gated`, an `EventSource` that marks each `poll` and the
   `read` that follows as reading and waits while paused. `main` wraps `Crossterm` in it.
   `SystemOpener::k9s` pauses the gate before leaving the terminal: no new poll starts and the
   pause waits only for the poll in flight. A plain mutex was the first cut; it is not fair, and
   the events thread took it back within microseconds of each poll, so the handover waited
   seconds while keys were still read (review round 1). The events thread stops at its next poll (at most 250 ms)
   and never reads k9s's keys. Ticks pause too; the first tick after k9s exits catches the
   clock up.
6. Fetches keep running while k9s is open. Their inputs queue on the channel and are drawn on
   return. `gh` and `kubectl` never inherit the terminal (`src/sources/AGENTS.md`), so they do
   not write over k9s.
7. The popup letter is `k`, the issue's choice: like `c` it writes nothing, so it may share a
   Normal-mode key (`k` moves up there). `src/app/AGENTS.md` records it as the second exception.

### States

| State | What the user sees |
| --- | --- |
| Row selected, k9s on `PATH` | conveyor disappears, k9s opens on the pods of that context and namespace; quitting k9s brings conveyor back, same column, tab and row |
| The column's last refresh failed | `S` refuses: `the last refresh failed; press r and try again` |
| The row has its own error (kubectl failed for that env) | the popup still opens: context and namespace come from the config, not the fetch |
| Nothing selected (no environments configured) | `S` refuses: `nothing selected` |
| `context` or `namespace` empty in the config | that flag is left out; k9s uses the kubeconfig's current one |
| k9s not on `PATH` | the screen flashes once (the terminal was already handed over); footer: `k9s not found on PATH` |
| k9s exits non-zero (bad context, k9s's own error) | conveyor comes back; footer: `k9s exited with <code>`; the reason is in k9s's own log |
| k9s killed by a signal | conveyor comes back; footer: `k9s stopped by a signal` |
| k9s dies with the terminal raw (`kill -9`, a crash) | the saved cooked mode is put back before conveyor re-enters raw mode, so quitting conveyor leaves the shell cooked |
| `--demo` | footer: `demo: k9s is not run`; the terminal is never left |
| A fetch lands while k9s is open | drawn when conveyor comes back |
| The terminal is resized while k9s is open | the first draw after k9s reads the new size |
| Keys typed while k9s runs | k9s reads them; conveyor never sees them (no quit on a `q` meant for k9s) |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `k9s` on `PATH` | footer `k9s not found on PATH` | resolved at each `k`, so a fresh install works without a restart | none |
| `context` and `namespace` from `[[repo.deploy.env]]` | empty: its flag is left out | config is read once at start, as for the fetch | none |
| The kubeconfig context k9s is handed | k9s shows its own error; quitting returns, footer `k9s exited with <code>` when it exits non-zero | k9s reads it at its start | the same kubeconfig as the fetch's `kubectl`; conveyor writes nothing to it |
| The terminal | n/a | resized while away: redrawn at the new size | the events thread pauses on the gate; fetch threads keep running with piped output; a worker panic is logged and leaves the terminal alone |

### Drawn text

| Case | What the popup shows |
| --- | --- |
| Narrowest body (tabs below `4 × ui.min_column_width`) | the popup's existing geometry: the title is cut with `…`, the offer `k  open in k9s` fits |
| CJK environment name in the title | measured in display width (`src/ui/AGENTS.md`, dialogs): a CJK character counts two and the title ends inside the popup |

## Tasks

1. The Deployed row carries its context and namespace.
2. `S` on Deployed opens `Manage <env>` with `k  open in k9s`; the default `menu` body and its
   message go.
3. Choosing it calls `Opener::k9s` from `run()` with the right target and clears the terminal;
   a failure lands in the footer; `--demo` refuses.
4. The events gate: `Gated` stops reading while `TERMINAL` is paused, and a pause is prompt.
5. `run_k9s`: the arguments, `not found`, the exit code, the signal; `SystemOpener::k9s` leaves
   the terminal, runs it, comes back (e2e under tmux with a `k9s` shim).
6. Docs: `src/app/AGENTS.md` (the action and the `k` exception), `README.md` (k9s under
   `## Dependencies` as optional), the help view's `S` row and the README key table, a `shoot`
   line for the popup in `scripts/screenshots.sh`, and the fragment `changes/phase-78-k9s.md`
   (`kind: feat`).

## Outcome

## Hurdles
