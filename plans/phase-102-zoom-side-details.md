# Phase 102: zoom shows the details beside the column on a wide terminal

## Context

The owner's request, approved with `gaswtr`. With a column zoomed (`z`) and the details pane open
(`d`), the pane sits under the column as it does with four columns, so on a wide terminal one
column stretches across the whole width over a short pane and most of each line is empty. On a
body wide enough for the four columns, zoom now puts the column on the left and the details on
the right.

## Verified facts (2026-12-14, at `61d2bbd`)

- `ui::draw` splits the body vertically, `[Fill(1), Percentage(details_percent)]`, whenever the
  details pane is open, then draws the zoomed column (or the four columns, or the column bar) in
  the top part.
- The four columns are drawn when `body.width >= min_column_width * cells(Stage::ALL.len())`;
  below that the narrow layout draws the column bar. `min_column_width` is at most
  `u16::MAX / 4`, so the product never overflows.
- `draw_details` splits its area left and right, details and log, while `L` has a log open.
- The dialogs, the `S` popup and the health popup are centred on `whole`, the body before the
  details split, so they do not move.
- Nothing hit-tests the screen (conveyor captures no mouse). `details_page` and `log_page` are
  written by `draw_details` from the areas it draws, so they follow whatever area it is given.
- `App::zoom` is read only by `ui::draw` (`src/app/AGENTS.md`, Zoom).

## Decided

1. Side by side when `app.zoom && app.details` and the body is at least
   `min_column_width × 4` wide, the width at which the four columns fit, and both panes of that
   split are at least `min_column_width` wide (measured on the areas the split draws, so the
   rounding matches); otherwise stacked as today. Not zoomed: unchanged.
2. The details take `[ui] details_percent` of the width, as they take it of the height when
   stacked. No new config key, no new key.
3. Side by side, the log of `L` stacks under the details inside the right pane, half each;
   everywhere else it stays beside the details.
4. The threshold is measured on the body, so the column bar check and this one agree.
5. Beside, the details and the log keep `details_percent` of the width and do not wrap, so long
   log lines are cut sooner (a known limit): wrapping would break the line-based scroll clamp,
   and the owner chose the log under the details, trading width for height.

## Widths (default `min_column_width = 36`, `details_percent = 40`)

| Body width | Zoom + details | Log (`L`) | Column width | Details title, a CJK title |
| --- | --- | --- | --- | --- |
| 143 | stacked, as today | beside the details | 143 | cut by the block at 141 cells, as today |
| 144 | side by side | under the details | 86 | cut at the details' inner width (56), as any long title |
| 160 | side by side | under the details | 96 | cut at 62 |
| 160, `details_percent = 90` | stacked: the column would get 16 cells, under 36 | beside the details | 160 | as at 143 |
| 144, `details_percent = 99` | stacked: the column would get 1 or 2 cells | beside the details | 144 | as at 143 |
| 144, `min_column_width = 0` | side by side at any width | under the details | 60% of the body | cut at the details' inner width |

A CJK title is two cells a character in the details' block title; ratatui cuts the title at
the block's width, which this change only moves.

## Outcome

- Zoom with the details open puts them right of the column, `details_percent` of the width,
  when the four columns fit the body; the log of `L` then stacks under the details. Elsewhere
  nothing changes.
- Round 1 added the guard on both panes: beside only when the column and the details, as the
  split draws them, are each at least `min_column_width` wide, so a large `details_percent` no
  longer squeezes the column (`details_percent = 90` at 160 stays stacked).
- Round 2's narrower details and log beside the column, whose lines do not wrap, became a known
  limit in `docs/known-limits.md`: wrapping would break the line-based scroll clamp.
- Tests: beside at 144, stacked at 143 and at `details_percent = 90`, the log under the details
  beside and beside the details when stacked.
- `docs/zoom.png` (`shoot zoom`) shows the view; `docs/details.png` and the recording show no
  zoom, so they did not change.

## Hurdles

- `design` the first threshold checked only that four columns fit, so a large `details_percent` squeezed the zoomed column (round 1) → code
- `design` beside the column the details and the log are narrower and do not wrap, so long log lines are cut sooner (round 2) → known limit
