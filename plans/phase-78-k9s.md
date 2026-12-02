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
3. `Opener` gains `k9s(&self, &K9sTarget) -> Handover`, beside `open` and `copy`: the same OS
   seam, already passed to `run()`, so no new parameter. `Handover` says whether the terminal was
   left and how k9s ended. `run()` puts an error in the footer; only when the terminal was left
   does it call `terminal.clear()` and drop every key until `Input::Resumed`. Tests use
   `FakeOpener`, which records the target; `DemoOpener` refuses without leaving.
4. `SystemOpener::k9s`, in order: stop the events thread (`events::suspend`: a stop flag the loop
   checks before each poll, the thread joined, then crossterm's pending events drained), ignore
   SIGINT and SIGQUIT as system(3) does (through `signal-hook`, already in the tree under
   crossterm, since `unsafe` is forbidden) for as long as the terminal is cooked, leave raw mode
   and the alternate screen, save the mode of `/dev/tty` (`stty -g` with it as stdin; skipped
   when there is no `/dev/tty`), run k9s, put the saved mode back (both `stty` calls and k9s
   spawned under `sources::spawning()`), enter raw mode and the alternate screen through
   crossterm (not `ratatui::init()`: it stacks a panic hook that restores the terminal, undoing
   `crash.rs` leaving it alone on a worker's caught panic), put the signals back, drain
   crossterm's pending events again, and start a fresh events thread, which sends
   `Input::Resumed` first. Every step back is attempted
   and the first error is reported. `open::run_k9s` spawns and judges the exit status without a
   terminal; the handover itself is proved by e2e tests under tmux.
5. History of the handover. Round 1 replaced a plain mutex around each poll (not fair: the
   events thread took it back within microseconds, so the handover waited seconds while keys
   were still read) with a pause flag and condvar. Round 2 found more holes in the same
   mechanism (keys read before the pause, Ctrl-C during k9s's start killing conveyor, `stty` on
   the wrong terminal, a clear after a refusal), so by "two strikes, then redesign" the gate went
   and the events thread is stopped and restarted instead: nothing on the poll path is shared
   with the handover any more. Round 3 closed the window's two edges: keys left in the tty as k9s
   quits are drained, and the signals are ignored for the whole cooked span, `stty` included.
   Ticks stop too; the first tick after k9s catches the clock up.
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
| k9s exits non-zero (bad context, k9s's own error) | conveyor comes back; footer: `k9s exited with <code> (see its log: k9s info)` |
| k9s killed by a signal | conveyor comes back; footer: `k9s stopped by a signal` |
| k9s dies with the terminal raw (`kill -9`, a crash) | the saved cooked mode is put back before conveyor re-enters raw mode, so quitting conveyor leaves the shell cooked |
| Ctrl-C or Ctrl-\ before k9s takes the terminal (a slow start) | k9s gets the signal, conveyor ignores it and comes back; footer: `k9s stopped by a signal` |
| Keys typed between `k` and the handover | dropped: they were meant for k9s |
| Keys left in the tty as k9s quits (a second `q` or Ctrl-C) | drained before the fresh events thread starts: they were meant for k9s |
| Ctrl-C while the shell mode is saved or put back | ignored like during k9s; a `stty` it kills shows `stty exited with …` in the footer |
| No `/dev/tty` | the mode is neither saved nor put back |
| `--demo` | footer: `demo: k9s is not run`; the terminal is never left, nothing is cleared and no key is dropped |
| A fetch lands while k9s is open | drawn when conveyor comes back |
| The terminal is resized while k9s is open | the first draw after k9s reads the new size |
| Keys typed while k9s runs | k9s reads them; conveyor never sees them (no quit on a `q` meant for k9s) |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `k9s` on `PATH` | footer `k9s not found on PATH` | resolved at each `k`, so a fresh install works without a restart | none |
| `context` and `namespace` from `[[repo.deploy.env]]` | empty: its flag is left out | config is read once at start, as for the fetch | none |
| The kubeconfig context k9s is handed | k9s shows its own error; quitting returns, footer `k9s exited with <code>` when it exits non-zero | k9s reads it at its start | the same kubeconfig as the fetch's `kubectl`; conveyor writes nothing to it |
| The terminal (`/dev/tty`) | the mode is not saved | resized while away: redrawn at the new size | the events thread is stopped and restarted; fetch threads keep running with piped output; a worker panic is logged and leaves the terminal alone |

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
4. The events thread stops on request and restarts after k9s; keys read before the handover are dropped.
5. `run_k9s`: the arguments, `not found`, the exit code, the signal; `SystemOpener::k9s` leaves
   the terminal, runs it, comes back (e2e under tmux with a `k9s` shim).
6. Docs: `src/app/AGENTS.md` (the action and the `k` exception), `README.md` (k9s under
   `## Dependencies` as optional), the help view's `S` row and the README key table, a `shoot`
   line for the popup in `scripts/screenshots.sh`, and the fragment `changes/phase-78-k9s.md`
   (`kind: feat`).

## Outcome

- Shipped in #156: `S` on a Deployed environment opens `Manage <env>` with `k  open in k9s`, which
  runs `k9s [--context C] [--namespace NS] --command pods` full screen and returns to the same
  column, tab and row when k9s quits. The `S manages My PRs, Merge queue and Main builds`
  refusal is gone; every column now has a `menu`.
- The handover went through three designs: a mutex around each poll (unfair, round 1), a pause
  flag and condvar (round 2 found more holes), then the events thread stopped, joined and
  restarted around k9s, with keys dropped until `Input::Resumed` and crossterm's queue drained on
  both sides. Round 3 closed its two edges (left-over keys, Ctrl-C during `stty`); round 4 was
  clean.
- While the terminal is cooked conveyor ignores SIGINT and SIGQUIT, through `signal-hook`, now a
  direct dependency (already in the tree under crossterm; `unsafe` is forbidden). The shell's
  `/dev/tty` mode is saved before k9s and put back after, so a k9s killed in raw mode leaves the
  shell cooked.
- A non-zero exit says where to read why: `k9s exited with <code> (see its log: k9s info)`.
- Five e2e tests under tmux prove the handover with a `k9s` shim: argv and return, a `q` meant
  for k9s, a k9s killed in raw mode, Ctrl-C during a slow start, a key left over as k9s quits,
  and Ctrl-C while the mode is put back.
- Two known limits added after the clean round: a Ctrl-C during k9s also fails a checkout in
  flight, and after the first `k` the signals take their default action even when conveyor was
  started with them ignored.
- `docs/k9s.png` shows the popup (`shoot k9s`); `docs/demo.gif` needed no new recording, since
  it opens `S` only on My PRs.

## Hurdles

- `process` an earlier session wrote the plan and stopped before any commit; this builder took over its uncommitted worktree, committed the plan and merged `main` (#153 had reorganised the guides) before building → none
- `design` the plan lacked the outside-reads and drawn-text tables `docs/process.md` asks for, and named a `Launcher` that `Opener` already covered; both fixed before code → none
- `review-loop` rounds 1 and 2 each found holes in the same terminal handover (an unfair mutex, then keys read before the pause, Ctrl-C during k9s's start, `stty` on the wrong terminal); by "two strikes, then redesign" the gate was replaced by stopping and restarting the events thread, and round 3 only closed its edges → code
- `test-seam` the first key-theft e2e test passed with the gate removed, because the shim's `read` won the race for the tty; a `sleep 1` before it made the test fail without the gate → code
- `test-seam` a race test for spawning k9s outside `sources::spawning()` never went red in 180 rounds and cost 19 s, so it was dropped and the lock is covered by the spawn-lock rule only → none
- `tooling` pushes went through plain git with both scrub checks instead of `scripts/ship.sh`, by owner override for this run → none
