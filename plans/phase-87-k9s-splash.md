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
  signals are ignored: `ui::splash::Splash` is a widget rendered into a buffer and written
  through the crossterm backend after a clear; the cursor stays hidden from conveyor's last frame.
  A `Terminal` is not used: dropping one shows the cursor, which then blinked on the splash. `run()` does not draw it, so
  `DemoOpener`, which never leaves the terminal, never shows it.
- Then it leaves raw mode only (`disable_raw_mode`), not the alternate screen. Re-entering the
  alternate screen after k9s stays as it was: k9s has left it by then.
- When the splash cannot be drawn, k9s still runs; the error is the first one the footer shows.
- Staying on the alternate screen lets k9s's own `?1049h` overwrite the cursor the terminal saved
  when conveyor started (xterm-style terminals keep one slot), so the shell prompt came back at
  k9s's last position (round 1). Round 1 read the cursor once at start, which went stale when a
  terminal reflowed on a resize and cost a query at every start (round 2: two strikes on the
  hand-off, so redesigned). Now, at `k`, `open::peek_at_the_shell` leaves the alternate screen,
  reads `cursor::position()` (the shell's current, reflowed cursor) and enters it again before
  the splash; after k9s, `open::take_back` moves the cursor there and then enters the alternate
  screen, so that entry saves the shell's position. A failed or unanswered query moves nothing,
  the behaviour before this phase. The shell screen flashes for a few milliseconds at open, the
  cost the issue already accepted at quit.
- k9s inherits stderr, as before this phase. Round 2 piped it to name k9s's first error line in
  the footer; round 3 found that any process k9s starts (a `background: true` plugin, `kubectl
  port-forward`) inherits the pipe, so conveyor could hang after k9s quit, and plugin prompts on
  stderr vanished. The pipe was taken back out rather than patched.
- Not fixed here: k9s's own error text (on stderr, and its `Boom!!` banner on stdout) lands on
  the splash and is wiped when conveyor comes back, where before this phase it stayed in the shell
  (#180).
- Not fixed here: when the terminal does not answer the cursor query, `take_back(None)` re-enters
  the alternate screen without re-saving the cursor, so the prompt can land at k9s's last
  position after conveyor quits (#181).
- Round 1: the splash is written as the diff of its buffer against an empty one, so the cell a
  wide character covers is never sent (the backend skips its `MoveTo` for a cell right after the
  last one, so a sent filler showed as a gap on a real terminal).
- Round 1, accepted: keys typed while k9s connects echo over the splash, since the terminal is
  cooked then. Turning echo off needs a second `stty` (or a new `rustix` dependency), and that
  `stty` would take the place of the one the phase 78 test interrupts with Ctrl-C.
- Round 1, checked and dropped: a cursor k9s leaves shown is hidden again, because ratatui's
  `draw` hides the cursor on every frame with no cursor position.
- With both context and namespace empty the second line is left out.
- When both lines do not fit the height, the first one stays.
- No `shoot` line in `scripts/screenshots.sh`: it drives the demo, whose opener never runs k9s,
  so the splash cannot be reached there.

## Design

1. `ui::splash::Splash` renders the two lines centred in its area.
2. `SystemOpener::k9s`: stop the events thread, ignore the signals, read the shell's cursor,
   draw the splash, leave raw mode, save the tty mode, run k9s, put the
   mode back, enter raw mode, move to the shell's cursor, enter the alternate screen, put the
   signals back, start the events thread. Every other step is unchanged.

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
| Keys typed while k9s connects | echoed over the splash (accepted); k9s still reads them |
| `k` pressed | the shell screen for a few milliseconds while its cursor is read, then the splash |
| conveyor quits after k9s | the shell prompt lands where the shell's cursor was at `k`, resizes included |
| The terminal does not answer the cursor query | the splash after crossterm's 2 s timeout; the prompt can land at k9s's last position after conveyor quits (#181) |
| k9s exits non-zero | its error text shows on the splash, then conveyor clears it; footer `k9s exited with <code> (see its log: k9s info)` (#180) |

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
3. The shell cursor is read at `k` and put back before the alternate screen is entered again
   (the escape order of both steps checked on a recording writer). tmux ignores a nested
   `?1049h`, so it cannot show the overwrite itself; the e2e shim imitates its outcome by moving
   the main screen's cursor after leaving the alternate screen, and the test proves the prompt
   comes back on the line after the shell's output. tmux keeps the cursor's row when it reflows
   on a resize, so no tmux test can tell a cursor read at start from one read at `k`: a test of
   it stayed green on the round 1 code and was dropped. It cannot prove which terminals keep one
   slot either.
4. The splash sends no cell a wide character covers (checked on the bytes sent).
5. Docs: the `k` bullet of `src/app/AGENTS.md`, the fragment `changes/phase-87-k9s-splash.md`
   (`kind: fix`).

## Outcome

- Built in #178: `S` then `k` on a Deployed environment shows `Opening k9s on <env>` and
  `<context> / <namespace>` centred on a blank screen until k9s draws. conveyor leaves raw mode
  only and keeps the alternate screen while k9s starts; the rest of the handover of phase 78 is
  unchanged and its five e2e tests stay green.
- `K9sTarget` carries the environment's name (`env`), set in `DeployedStage::menu`.
- One e2e test under tmux proves the splash is on screen, the alternate screen is on and the
  cursor hidden while a `k9s` shim sleeps; seven TestBackend tests cover the layout, empty
  values, cutting with `…` in cells, and a one-row terminal.
- Review: the shell cursor is read at `k` and put back before conveyor re-enters the alternate
  screen, so the prompt comes back in place after k9s (round 1 read it at start, round 2 moved
  the read to `k`); the splash no longer sends the cell a wide character covers. Echo over the
  splash while k9s connects is accepted. Round 2 piped k9s's stderr to the footer; round 3 took
  it back out (a process k9s starts could hang conveyor on the pipe).
- The review loop closed at round 3, the owner's round limit, with two shoulds logged as issues:
  k9s's error text wiped from the splash (#180), and the prompt misplaced when the cursor query
  fails (#181).
- No screenshot: `scripts/screenshots.sh` drives the demo, which never runs k9s.

## Hurdles

- `design` the first splash went through a fresh ratatui `Terminal`, whose drop shows the cursor, so a cursor blinked on the splash; the e2e test now asserts it hidden and the splash is written through the backend → code
- `test-seam` a TestBackend row read cell by cell shows a wide character's second cell as a blank, so the CJK expectation carries a space before `…` → none
- `review-loop` round 1 found that keeping the alternate screen lets k9s's own switch overwrite the terminal's saved cursor, so the prompt came back in the wrong place; the cursor was then read at start and put back → code
- `design` the splash wrote every buffer cell, including the one a wide character covers, which the backend sends without a `MoveTo`; it now writes the diff against an empty buffer → code
- `review-loop` round 2 found two more holes in the same hand-off (a cursor read at start goes stale on a resize reflow; k9s's stderr written onto the splash was wiped), so by "two strikes, then redesign" the cursor is read at `k` and k9s's stderr was piped to the footer → code
- `review-loop` round 3 found that the stderr pipe could hang conveyor on a process k9s started, so the pipe was taken back out and the wiped error text became #180 → code
- `test-seam` tmux keeps the cursor's row when it reflows on a resize, so a test for the stale cursor stayed green on the round 1 code and was dropped → none
- `test-seam` an e2e test waited a fixed 500 ms after k9s before its `q`; it now waits for the splash and then for conveyor's redraw, after which no key is dropped → code
- `tooling` commits and pushes went through plain git with the checks of `scripts/AGENTS.md` instead of `scripts/ship.sh`, by owner override → none
