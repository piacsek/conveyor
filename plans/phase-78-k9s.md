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

1. The row carries `context` and `namespace` (set in `fetch.rs` next to `target`) and a `key()`
   from its system and env name, so the popup can tell when the selection moved.
2. `DeployedStage::menu` returns the popup; the offer is `Choice::K9s(K9sTarget { context,
   namespace })`. Choosing it yields `Request::K9s(target)`.
3. `run()` does not send that request to a worker: it owns the terminal, so it calls a
   `Launcher` passed in beside the `Opener`. Tests pass a fake that records the target and
   answers a result; `DemoLauncher` refuses.
4. `CliLauncher` (in `src/open.rs`, the OS seam, not `sources/`): take the events gate,
   `ratatui::restore()`, spawn `k9s` with inherited stdin, stdout and stderr, wait,
   `ratatui::init()`, release the gate. `run()` then calls `terminal.clear()` so the next draw
   repaints everything.
5. The events gate: a mutex the events thread holds around each `poll`/`read`. The launcher
   takes it before restoring the terminal, so the events thread stops reading at its next poll
   (at most 250 ms) and never sees k9s's keys. Ticks pause too; the first tick after k9s exits
   catches the clock up.
6. Fetches keep running while k9s is open. Their inputs queue on the channel and are drawn on
   return.

### States

| State | What the user sees |
| --- | --- |
| Row selected, k9s on `PATH` | conveyor disappears, k9s opens on the pods of that context and namespace; quitting k9s brings conveyor back, same column and row |
| The column's last refresh failed | `S` refuses: `the last refresh failed; press r and try again` |
| The row has its own error (kubectl failed for that env) | the popup still opens: context and namespace come from the config, not the fetch |
| Nothing selected (no environments configured) | `S` refuses: `nothing selected` |
| `context` or `namespace` empty in the config | that flag is left out; k9s uses the kubeconfig's current one |
| k9s not on `PATH` | conveyor stays on screen; footer: `k9s not found on PATH` |
| k9s exits non-zero (bad context, Ctrl-C) | conveyor comes back; footer: `k9s exited with <code>` |
| k9s killed by a signal | conveyor comes back; footer: `k9s stopped by a signal` |
| `--demo` | footer: `demo: k9s is not run`; the terminal is never left |
| A fetch lands while k9s is open | drawn when conveyor comes back |

## Tasks

1. The Deployed row carries its context, namespace and a row key.
2. `S` on Deployed opens `Manage <env>` with `k  open in k9s`; the default `menu` body and its
   message go.
3. Choosing it reaches a `Launcher` from `run()` with the right target; failures land in the
   footer; `--demo` refuses.
4. The events gate: the events thread stops reading while the gate is held.
5. `CliLauncher`: leave the terminal, run k9s, come back and redraw.
6. Docs: `src/app/AGENTS.md` (the action), `README.md` (k9s under `## Dependencies` as
   optional), the help view if the `S` row names the columns, a `shoot` line for the popup in
   `scripts/screenshots.sh`, and the fragment `changes/phase-78-k9s.md` (`kind: feat`).

## Outcome

## Hurdles
