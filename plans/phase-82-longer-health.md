# Phase 82: merge queue health over this quarter, this year and last year (#160)

## Context

Phase 81 (#157, v0.43.0) shipped the merge queue health popup (`H`) for today, this week and
this month. The owner asked (#160) for three longer periods after `this month`: this quarter,
this year and last year, reached with `←/→`. A year is about 17,000 pull requests on a busy
queue, so the search, the bars and the demo all have to stretch. A cache on disk stays out of
scope.

Phase 80 is reserved for the sweep (#154); this phase takes 82.

## Verified facts (2026-12-02)

- Everything in phase 81's "Verified facts" still holds: the query, the 1,000-result cap per
  search, `updated:>=<time>` and `updated:<a>..<b>` taking a time.
- A search qualifier `created:<=<time>` takes a time like `updated:` does (GitHub's search
  syntax for dates); the two combine with a space as an AND.
- `fetch_health` splits a window on `updated`, from the period start to now, newest first. For
  a closed period the windows still partition every pull request updated since the period
  start; `created:<=<end>` only removes from each window the ones opened after the period, so
  every window still covers every pull request with an event in the period, and its count can
  only be lower than without the qualifier, so it stays under the cap at a split no finer than
  today's.
- `App::read_health` drops the readings of the same repository and period whose start differs.
  The new periods go through the same `HealthKey { repo, period, since }`, so a new quarter or
  year drops the old one's reading, and last year's start changes only on 1 January, so a closed
  period is read once per session unless `r`.
- `Period::end(now)` recomputes the start from the time it is given. The app passes it the
  period start; for last year that start would land in the year before. `end` must therefore
  take the period start, not a time inside the period.
- The demo answers every health search with all its pull requests and `issueCount` = all of
  them (about 750 over 35 days). Over two years that is over 1,000, so `fetch_health` would
  split down to the minute on every window: the demo must honour the `updated:` window, the
  `created:` bound and the cursor.
- The demo numbers its pull requests by their place in the list and anchors its hours to now,
  so two calls of one reading a few seconds apart see different numbers for the same pull
  request: a pull request read in two windows would be counted twice. Its hours must be fixed
  in time.

## Decided

From #160 (owner):

1. Three more periods after `this month`: **this quarter** (since 1 January, April, July or
   October, local), **this year** (since 1 January) and **last year** (the whole previous
   calendar year). `←/→` reach them and stop at the ends (today, last year).
2. A closed period searches `repo:<r> is:pr updated:>=<start> created:<=<end>`; events are
   kept by their own time, as today.
3. The x-axis spans the whole period; coarser steps make a year fit the plot.
4. Cache in memory, per repository and period start, as today.
5. `b`, the totals and "kicked, then merged unchanged" work as for the other periods.

Taken by the builder (smallest reversible choice):

6. **The steps are 1h, 3h, 6h, 12h, 1d, 2d, 1w, 2w and 4w, for every period**, the finest
   whose bar count fits. A bar is a fixed length from the period start, as today; a calendar
   month would make bars of different lengths and every bar's span a calendar lookup. 4w gives a
   year 14 bars, the last one a day or two long. One list for every period means this month at
   36 columns now draws 2d bars instead of `too narrow for the chart`.
7. **A week bar starts on the period's first day**, not on a Monday: 1 January is any weekday.
8. **Labels on the longer periods are month starts**: this quarter labels each month (`Jan 1`,
   `Feb 1`, `Mar 1`), this year and last year each quarter (`Jan`, `Apr`, `Jul`, `Oct`). A label
   sits at the start of the bar holding it.
9. **A bar of 2d or more is named by its first and last day**, `Jan 1–Jan 7`; a 1d bar keeps
   `Mon Jan 11`.
10. **The period bar drops periods before the active one behind `… │ `** when the six do not
    fit (69 cells; an 80-column popup has 76), as the tab bar does, and cuts after the active
    one with `…`; the tab bar's code is shared, not copied.
11. **`end` is passed to `fetch_health` only for last year** (`until`), computed in the worker
    from the period start and the offset conveyor started with; an open period's search is
    unchanged.
12. **The demo keeps two years of hourly history**, fixed to the hour in UTC, so last year is
    whole whenever the demo runs; each pull request's number comes from its hour, and the demo
    answers a search with only the pull requests updated in its window and created by its bound,
    100 a page, with a cursor.
13. **Only the latest read asked for runs** (review rounds 1 and 3). `App::health_latest`, a
    shared `Arc<Mutex<Option<HealthKey>>>`, holds the key of the last read requested, written
    by the app before the request is sent; the worker checks it between calls and gives up with
    `News::Abandoned` when a newer request is waiting, and skips a queued read the same way.
    Glancing at a period already read, closing the popup or reopening it sends nothing and so
    abandons nothing: the read keeps filling in the background. An abandoned reading is never
    Ready with partial data: the app drops it, or asks again when its period is on screen.
    Coming back to a period still reading makes its key the latest again (review round 4), so
    the newer request queued behind it is skipped instead of restarting it from zero.
    Round 1 abandoned any read whose period left the screen, which threw away minutes of calls
    on a glance or an `Esc`. Accepted (round 4, the third round on this mechanism): any newer
    request, however cheap (`H` on another repository's today), drops an expensive read left
    running; the latest request wins, and the dropped one starts again from zero when shown.
14. **A reading from an earlier local day says the day** (review round 3): `read at Mon Nov 30
    09:14` instead of `read at 09:14:00`, since a quarter or a year is kept until `r`.

### States: what the popup shows

| State | Popup |
| --- | --- |
| this quarter, first open | loading, then bars from the quarter's start to its end, later bars empty |
| this year | bars from 1 January to 31 December, later bars empty |
| last year (closed) | every bar holds data; `h` first selects the last bar (the one holding now is past the end) |
| last year, reopened or left and back | the reading is kept, nothing sent |
| `r` on last year | read again |
| a new quarter or year starts in a session | a new key; reading it drops the old one's reading |
| 1 January: this year and this quarter start the same day | two keys, two readings |
| 1 January: last year becomes the year just ended | a new key, read on open |
| a leap year (366 days) | 1w: 53 bars as for 365; 4w: 14 bars, the last 2 days long |
| a period whose start fell in another DST offset | buckets by the offset conveyor started with (known limit); an hour is lost in a bar of 2d or more |
| last year, pull request opened after 31 December | not searched (`created:<=`) |
| last year, pull request opened before and updated since | searched, events after 31 December dropped |
| a kick in last year merged unchanged in this year | counted as unchanged in last year, as a merge after the period is today |
| `→` on last year | nothing (stops at the end) |

### Outside reads

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| GitHub search and timelines through `gh` | the failure line, as today | a year takes minutes; pull requests updated meanwhile can move between windows (known limit) | the rate limit: about 170 calls for a year on a busy queue, 5,000 points an hour |
| the local offset | 0 in tests | DST between the period start and now (known limit) | none |

### Text drawn

| Case | 80 × 30 | 40 columns | 21 columns | CJK repository name |
| --- | --- | --- | --- | --- |
| period bar | all six (69 cells) | from the active one back as far as fits behind `… │ `, cut after with `…` | the active one alone | n/a |
| this quarter chart | 46 × 2d | 14 × 1w | 7 × 2w | n/a |
| this year, last year chart | 53 × 1w | 27 × 2w | 14 × 4w; under that `too narrow for the chart` | n/a |
| month labels | `Jan 1`, `Feb 1`, `Mar 1` / `Jan` `Apr` `Jul` `Oct` | those that fit | those that fit | n/a |
| title | as today | as today | as today | clipped by the border, as today |

## Design

- `model::health::Period`: `Quarter`, `Year`, `LastYear`; `start(now, offset)`; `end(start,
  offset)` from the start; `closed()` for last year. `STEP_HOURS` gains 48, 168, 336 and 672.
- `sources::health::fetch_health(gh, repo, since, until, now, progress)`: `until: Option` adds
  ` created:<=<until>` to every window's query.
- `main`: the worker passes `until` for a closed period.
- `ui::health`: the period bar through the tab bar's shared helper; date marks per period
  (calendar months for the longer ones); a bar name over several days.
- `sources::demo::health`: two years of hourly history fixed in time, filtered by the query's
  window and bound, paged by a cursor.

## Tasks

1. The plan, `PLAN.md`, `plans/metrics.md` (row 81 backfilled).
2. The three periods: `Period`, `←/→`, start and end, the cache for a closed period.
3. Last year's search: `created:<=<end>` in every window.
4. Coarser steps, month labels and the names of bars over several days.
5. The period bar drops periods before the active one when it does not fit.
6. The demo: two years of history, windows, bound and pages; measure a year.
7. Guides, known limits, the screenshot, the fragment.

## Outcome

- Built as planned: the three periods, last year's bounded search (`HealthKey::until`, passed by
  the worker), the steps 2d, 1w, 2w and 4w, month labels, bar names over several days, the period
  bar sharing the tab bar's code (`columns::tab_line`), and the demo's two years of history
  searched by window, bound and page. `docs/queue-health.png` now shows this year.
- Decisions 6 to 12 above were taken by the builder under the owner's "smallest reversible
  choice" rule.
- Loading a year, measured: in `--demo` (release build) this year read 7,051 pull requests in 79
  calls in 0.18 s, last year 7,667 in 92 calls in 0.27 s, this quarter 1,318 in 15 calls in
  0.03 s; a debug build took 1.6 s and 2.4 s for the two years. On GitHub, the health query on a
  public repository took 3 to 5 s a page (0.8 to 1 s without `timelineItems`), so a busy queue's
  year of about 170 calls one after another takes about 10 to 15 minutes. That is a new known
  limit; reading windows in parallel or a cache on disk are the next steps if it is too slow.
- The real queue the issue asked to measure on was not read: the tests and this build reach no
  employer repository.
- Two tests of phase 81 asserted `too narrow for the chart` for this month at 36 and 38 columns;
  with 2d bars a month fits there now, so they became year tests at 20 and 21 columns (seen red
  by making `step` ignore the width) and a new test pins the month's 2d bars.
- Phase 81's "a new period start drops the older readings" holds for the new periods: last
  year's start moves on 1 January and the test `a_new_year_reads_last_year_again_and_drops_the_year_before`
  pins it.
- Five review rounds, the fifth clean. Three of them hit which read runs: round 1 read only the
  period on screen, round 3 replaced that with "the latest request wins" (decision 13), round 4
  made coming back to a period still reading the latest again and accepted that any newer
  request drops a read left running (`docs/known-limits.md`). The tab bar took two rounds.
- The minor findings after the clean round were fixed in one ship: the demo's rate in the
  sources guide, decision 12, and a popup with room for only the active period now shows it
  whole instead of cut.

## Hurdles

- `api-shape` A page of the health query takes 3 to 5 s on GitHub, so a year on a busy queue
  takes minutes, far over the issue's "a minute or more" → known limit
- `test-seam` The demo answered every search with all its pull requests and anchored its hours
  to now, so a longer history would have split every window to the minute and numbered the same
  pull request differently from one call to the next → code
- `design` `Period::end` recomputed the start from the time it was given, which for last year
  lands a year early; it now takes the start → code
- `test-seam` Two tests pinned `too narrow` for a month at 36 and 38 columns, which the coarser
  steps made fit → code
- `review-loop` Round 1 found that each `→` queued a read for every period it passed, so last
  year waited behind this year's minutes of calls; the worker now reads only the period on
  screen → code
- `review-loop` Round 1 also found the tab bar dropping the first tab when the tabs fit exactly,
  and demo spells still tied to the clock → code
- `review-loop` Round 2 found the round 1 fix of the tab bar cut the active tab when the tabs up
  to it filled the width and more followed; the second round on that code rewrote the choice of
  the first tab as one computation (everything fits, else room for ` │ …` after the active one)
  → code
- `review-loop` Round 2 also found the wanted key written after the request it should precede,
  so an idle worker could abandon a fresh read → code
- `review-loop` Round 3, the second round on the abandon rule, redesigned it: a read is
  abandoned only for a newer request, not when its period leaves the screen → code
- `review-loop` Round 4 found that stepping to an unread period and straight back left the
  newer key as the latest, so the read in flight was dropped and restarted → code
- `review-loop` Round 4 also found a cheap newer request dropping an expensive read left
  running; accepted, since the latest request wins → known limit
- `review-loop` The minors after the clean round 5 found the tab bar still cutting the active
  tab when only it fits, and the demo's rate overstated in the guide and the plan → code
- `ci` A GitHub Actions outage (16:26Z to about 19:25Z) kept CI from running on the pull request;
  the local gates of `ship.sh` ran throughout → none
