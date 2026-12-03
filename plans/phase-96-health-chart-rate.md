# Phase 96: the merge queue health chart says what its bars count, and switches to a rate (#158)

## Context

Issue #158, the owner's. Nothing on the merge queue health chart says what a bar counts or how
long it covers, and a count alone hides a quiet week where most of the few pull requests queued
were kicked. Phase 94 is a parked pull request and phase 95 a sweep the owner runs himself.

## Verified facts (2026-12-03, at `096ff44`)

- `totals(pulls, from, to)` counts each add inside the span once, by what ended its stay, and a
  kick in the bar of its add (#212); `kicks_at` gives the add time of each kicked add.
- The step comes from `step(length, columns)` over `STEP_HOURS` (1h, 3h, 6h, 12h, 1d, 2d, 1w,
  2w, 4w); `App::health_step` reads it at the last drawn plot width.
- `chart` in `src/ui/health.rs` gives the chart what the tail (scope, tree, insights) leaves;
  the insights keep the chart its axis, dates and one row (`MIN_CHART`).

## Decided

Given by the issue and the orchestrator:

- The title reads `kicked pull requests per <step>` or `kick rate per <step> (%)`, cut with
  `…` when narrow; the step in words (`hour`, `3 hours`, `day`, `2 days`, `week`, `2 weeks`).
- `t` toggles count and rate; the popup opens in count mode; the hint shows `t count/rate` (`t rate` from round 2, see below).
- A bar's rate is its `kicked` over its `queued`, the same rules as the tree, so a selected
  bar's value matches its tree.
- The tree's `kicked` row is drawn in the bars' red, from one constant.
- With a bar selected the scope line adds `· N kicked` or `· N% kicked`, `–` for a bar that
  queued nothing; a bar that queued nothing draws no bar in rate mode.
- No `R` key and nothing from the parked #210.

Decided by the builder:

- The title takes a chart row; when the chart would be left with no row, the title goes first,
  never the axis or the dates. Read literally ("only when a row is spare") the title would show
  or not by the parity of the room, since the rows fill the room and round down to even.
- The mode stays across period changes while the popup is open, like the selected period's
  reading; closing and opening the popup starts in count mode again.
- The rate's ticks are round tops of whole percents (the highest bar's rate rounded up); the
  scope line's rate is a whole percent, rounded to nearest, as the issue's `31%`.

### Drawn text

| Case | What shows |
| --- | --- |
| Narrowest popup that still draws a chart | the title cut with `…` |
| A bar that queued nothing, rate mode | no bar; `– kicked` on the scope line when selected |
| A bar with adds and no kick, rate mode | no bar (0%); `0% kicked` when selected |
| Too short for a title and one row | the title is left out, the row, axis and dates stay |
| CJK text | none drawn: the title and scope words are fixed ASCII |

## Tasks

1. The title line, its step in words, cut when narrow, dropped before the last chart row.
2. `t` toggles the bars and ticks to the kick rate; the title follows; the hint shows `t`.
3. The scope line names the selected bar's value in the mode shown.
4. The `kicked` row in the bars' red.
5. Docs: `src/ui/AGENTS.md`, `src/app/AGENTS.md`, `docs/queue-health.png`, the fragment.

## Outcome

- The popup draws `kicked pull requests per <step>` above the chart; `t` switches to
  `kick rate per <step> (%)`, whose bars and ticks are each bar's kicked over its queued
  (`Bar::value`, `adds_at` and `kicks_at` bucketed per bar).
- A selected bar's value follows the scope line (`· 19 kicked`, `· 67% kicked`, `· – kicked`),
  from the same `totals` as the tree; the tree's `kicked` row is drawn in `KICKED` red.
- Round 1: the tick labels are sized for the wider of the two modes, so `t` on a narrow popup
  no longer changes the step and moves the selected bar to another span; a rate chart where
  nothing was queued tops at 100.
- Round 2: the hint reads `t rate`, since `t count/rate` pushed `Esc close` off the two hint
  lines of a 36-column terminal; the insights leave the title its line; a bar whose kicks round
  to 0% reads `<1% kicked`. After merging #210's `R re-read` into the hint, both entries fit two
  lines with `Esc close` from a 42-column terminal (#210's hint alone needed 37).
- The hint reads `t rate`; the popup's keys are not in `ui::help::KEYS`, so the README is
  unchanged.
- Tests: `tests/health/rate.rs`; two row counts in `tests/health/insights.rs` moved by the
  title's line. `docs/queue-health.png` rerendered with a bar selected; `scripts/screenshots.sh`
  learned a `pause` key so the selection lands after the demo's reading.

## Hurdles

- `design` Read literally, "the title goes before a chart row does" showed the title only when
  the room's parity left a spare line, so it came and went with the popup's height; the title now
  takes a row and goes only before the last one → none
- `tooling` `scripts/screenshots.sh` sends its keys at once, so `h` landed before the demo's
  reading and selected nothing; a `pause` key waits a second → code
- `review-loop` The tick labels followed the mode, so on a narrow popup `t` changed the step and
  the selected bar's span (round 1); the labels now reserve the wider mode's width → code
