# Phase 114: apply one action to several pull requests at once

## Context

Issue #300, written by the owner: in My PRs, `J` and `K` select a range of pull requests, and
`S` then applies one action to all of them.

## Design

- Selection (`src/app/selection.rs`): an anchor and the keys from the anchor to the cursor in
  the active tab's visible order. The first `J`/`K` anchors at the cursor and moves it down/up.
  Plain `j`/`k`/`g`/`G`, `h`/`l`, a tab switch and a filter change clear it; `Esc` clears it
  before anything else. A pull request gone after a refresh drops out; the others stay.
  `J`/`K` in another column do nothing.
- Drawing: every line of a selected card starts with the cyan `▌`; the cursor's first line
  reads `▶` while it is in the selection; the PRs column title gains `N selected` on the right.
- `S` with 2 or more selected opens `Manage N pull requests`: `m` merge, `u` update branch,
  `f` rerun failed jobs, `a` enable auto-merge, `v` approve, `t` mark ready, `x` close PRs, each
  with `k of N` on the right. A pull request counts when its own offer for that letter is Ok and
  is the batch's intent. At 0 the line is dim.
- Picking one recomputes each pull request's own offer, sends one existing write per eligible
  pull request (no per-PR confirm), skips the rest and those with a write in flight, and once
  every write finished shows `<action>: X done, Y skipped (#N reason)`. `x` asks
  `close N PRs? y/n` first.

## Outcome

- `J`/`K` select a range in My PRs; `S` with 2 or more selected opens `Manage N pull requests`
  and sends one existing write per eligible pull request, then one notice sums it up.
- Decided: the cursor inside a selection reads `▶` on its first line, since every selected card
  already carries the cursor's `▌` and the issue's drawing keeps `▶` as the cursor.
- Decided: picking a line at `0 of N` closes the menu with the summary notice
  (`mark ready: 0 done, 3 skipped (#1 is not a draft)`) rather than staying open.
- Decided: a write that fails counts as `failed`, not `skipped`: `approve: 1 done, 1 failed`.
- Decided: the selection clears when the last write of the batch finishes, as the issue orders.
- Decided: no new `Action` variant; the batch pushes its requests to `App::outbox`.
- `docs/details.png` shows a two-card selection; `docs/batch.png` (new `shoot batch`) shows the
  menu. `docs/demo.gif` was not rerecorded: its script did not change.
- Skipped: nothing the issue asked for.

## Hurdles

- none recorded
