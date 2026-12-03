# Phase 87: a loading screen while k9s starts (#175)

## Context

Issue #175, the owner's. `S` then `k` on a Deployed environment hands the terminal to k9s
(`plans/phase-78-k9s.md`). Until k9s has connected to the cluster and drawn its first frame, the
screen shows whatever the shell printed before conveyor started, for a few seconds, which looks
as if conveyor crashed. Phase 85 is skipped on purpose: the owner runs the sweep by hand later.

## Verified facts (2026-12-03, at `fda0840`)

- `SystemOpener::k9s` (`src/open.rs`) calls `ratatui::try_restore()`, which leaves raw mode and
  the alternate screen, before it saves the tty mode and runs k9s. That is the shell screen the
  issue sees.
- k9s enters the alternate screen itself and leaves it when it quits.
- `K9sTarget` holds `context` and `namespace` only; the environment's name is the row's `env`
  (`Deployment::env`), which `DeployedStage::menu` already puts in the popup title.
- After the handover `run()` calls `terminal.clear()` and redraws, so whatever is on the
  alternate screen when conveyor comes back is wiped.

## Decided

Given by the orchestrator:

- The splash is the issue's: `Opening k9s on <env>` on the first line, `<context> / <namespace>`
  on the second (an empty value left out, and the ` / ` with it), centred on an otherwise blank
  screen. On a narrow terminal each line is cut with `…`, measured in cells, never wrapped.
- The splash is not part of `docs/details.png`: it is not the main interface.
- Every guarantee of the `k` bullet in `src/app/AGENTS.md` holds and keeps its tests green.

Decided by the builder:

- `K9sTarget` gains `env`, set in `DeployedStage::menu` next to `context` and `namespace`.
- `SystemOpener::k9s` draws the splash itself, after the events thread is stopped and the
  signals are ignored, through a fresh `Terminal` on stdout that is cleared first (a fresh
  terminal diffs against an empty buffer, so a blank cell would otherwise keep the old frame).
  `run()` does not draw it, so `DemoOpener`, which never leaves the terminal, never shows it.
- Then it leaves raw mode only (`disable_raw_mode`), not the alternate screen. Re-entering the
  alternate screen after k9s stays as it was: k9s has left it by then.
- When the splash cannot be drawn, k9s still runs; the error is the first one the footer shows.
- With both context and namespace empty the second line is left out.
- When both lines do not fit the height, the first one stays.
- No `shoot` line in `scripts/screenshots.sh`: it drives the demo, whose opener never runs k9s,
  so the splash cannot be reached there.

## Design

1. `ui::splash::draw(frame, target)` renders the two lines centred in the frame's area.
2. `SystemOpener::k9s`: stop the events thread, ignore the signals, draw the splash, leave raw
   mode, save the tty mode, run k9s, put the mode back, enter raw mode and the alternate screen,
   put the signals back, start the events thread. Every other step is unchanged.

### States

| State | What the user sees |
| --- | --- |
| `k` pressed, k9s takes a few seconds to connect | the splash, until k9s draws its first frame |
| k9s quits | the shell screen for a few milliseconds (accepted by the issue), then conveyor as before |
| k9s not on `PATH` or exits before drawing | the splash, then conveyor with the footer's error |
| Empty `context` or `namespace` | the second line holds the other one alone |
| Both empty | only the first line |
| Terminal narrower than a line | the line is cut with `…` |
| Terminal one row high | only the first line |
| `--demo` | no splash: `demo: k9s is not run` in the footer, as before |

### Drawn text

| Case | What the splash shows |
| --- | --- |
| Narrow terminal | each line cut with `…`, measured in display cells |
| CJK environment name | measured in display width: a CJK character counts two |

## Tasks

1. The splash renders on a TestBackend: both lines centred, an empty value left out, cut on a
   narrow terminal.
2. `k` keeps the alternate screen and shows the splash while k9s starts (e2e under tmux with a
   `k9s` shim); the five e2e tests of phase 78 stay green.
3. Docs: the `k` bullet of `src/app/AGENTS.md`, the fragment `changes/phase-87-k9s-splash.md`
   (`kind: fix`).

## Outcome

## Hurdles

- none recorded
