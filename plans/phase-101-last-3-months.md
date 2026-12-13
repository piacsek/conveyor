# Phase 101: merge queue health shows the last 3 months instead of the calendar quarter (#264)

## Context

Issue #264, the owner's. The `this quarter` period of the merge queue health popup ran from 1
January, April, July or October to now, so early in a quarter it held a few days and said
almost what `this month` says. It becomes `last 3 months`, a rolling window from the same day
three months before today up to today, in the same place between `this month` and `this year`.

## Verified facts (2026-12-13, at `09631fc`)

- `Period::start(now, offset)` turns a local date into local midnight by the offset conveyor
  started with; `Period::end(start, offset)` takes only the start. `HealthKey` holds the start,
  so a new day is a new key for every period whose start moves with the day.
- `Period::end` feeds the chart's length (`App::health_length`), the bar holding now, and the
  months `R` forgets; only last year's end bounds a search (`HealthKey::until`).
- `read_cached` already reads the UTC month holding a start that falls inside it whole and
  writes it once that month ended `SETTLE` ago; a three-month start always falls in such a month.
- Nothing persisted or configured spells `quarter`: the cache files are named by UTC month, and
  the period is chosen only with `←/→`.

## Decided

1. `Period::Quarter` becomes `Period::ThreeMonths`, labelled `last 3 months`.
2. Start: local midnight of the same day three months before today, clamped to the last day of
   a shorter month (May 31 starts on February 28, or 29 in a leap year).
3. End: the midnight after the last day whose window starts there, since several days share a
   clamped start (May 28 to 31 all start on February 28). So the window always holds today, and
   on those days it keeps up to 3 empty days at its end.
4. Bars stay fixed lengths from the start, as for every period: a bar every two days, the last
   one a day long when the window holds an odd number of days.
5. The axis labels each 1st of a month inside the window, at the bar holding it, and the first
   bar only when the window starts on a 1st.
6. `docs/queue-health.png` shows the tabs, so it is rerendered; no other image shows the popup.

## Outcome

- `Period::ThreeMonths` replaces `Period::Quarter`: label, start, end; the tab strip and the
  scope line read `last 3 months`.
- The axis labels come from `firsts(since)` in `src/ui/health.rs`.
- Tests: the start (same day, clamped, leap day, local clock), the end (today, a clamped start, a
  leap year), the chart's first bar, the labels (from a mid-month start and from a 1st), the
  scope line, the tab strip widths (one column wider), and the cache with a window starting
  inside a UTC month.
- `docs/queue-health.png` rerendered.
- Skipped: nothing the issue asks for.

## Hurdles

- none recorded
