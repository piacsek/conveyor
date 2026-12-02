# Phase 81: how often failing builds kick pull requests out of the merge queue (#157)

## Context

The Merge queue column shows what is queued now and nothing of the past. A queue is unhealthy
when its builds fail and kick pull requests out, usually a flaky test. The owner asked (#157)
for a popup, opened from the Merge queue column for the repository of the focused tab, that
graphs those kicks over today, this week or this month and totals what entered, merged, was
kicked and was removed otherwise. The `t` toggle to a kick rate (#158) is out of scope.

Phase 80 is reserved for the sweep (#154); this phase takes 81.

## Verified facts (2026-12-02)

- From #157, read on a real queue (no data kept): `RemovedFromMergeQueueEvent` has `actor`,
  `beforeCommit`, `createdAt`, `enqueuer`, `id`, `mergeQueue`, `pullRequest` and `reason:
  String` (nullable); `AddedToMergeQueueEvent` the same minus `beforeCommit` and `reason`.
  Reasons seen: `failed_checks`, `merged`, `manual`, `merge_conflict`, `checks_timed_out`,
  `stack_invalidated`. Every merge also writes a removal with reason `merged`. A failed merge
  group removes one pull request; the ones behind it read `stack_invalidated`. A pull request
  can be kicked several times before it merges. About 45 pull requests are updated a day.
- Read again at `220e485` with `gh api graphql` on public repositories (this one and
  `github/docs`, which has a queue): the query below runs as written; `search(type: ISSUE)`
  answers `issueCount` and `pageInfo`; a search qualifier takes a time,
  `updated:2026-12-01T00:00:00+00:00..2026-12-02T23:59:59+00:00` and `updated:>=<time>`; a
  removal's `reason` reads lower case (`merged`). `PullRequestCommit` has no `createdAt`: its
  time is `commit { committedDate }`.

  ```graphql
  search(query: $q, type: ISSUE, first: 100, after: $after) {
    issueCount
    pageInfo { hasNextPage endCursor }
    nodes { ... on PullRequest { number url
      timelineItems(last: 100, itemTypes: [ADDED_TO_MERGE_QUEUE_EVENT, REMOVED_FROM_MERGE_QUEUE_EVENT,
        MERGED_EVENT, PULL_REQUEST_COMMIT, HEAD_REF_FORCE_PUSHED_EVENT]) { nodes { __typename
        ... on AddedToMergeQueueEvent { createdAt } ... on RemovedFromMergeQueueEvent { createdAt reason }
        ... on MergedEvent { createdAt } ... on HeadRefForcePushedEvent { createdAt }
        ... on PullRequestCommit { commit { committedDate } } } } } }
  }
  ```
- Search answers at most 1,000 results per query, whatever `issueCount` says.
- `H` is unbound in Normal mode. The help pane fills an 18-row terminal with its 15 lines.

## Decided

From #157 (owner, 2026-12-02):

1. `H` on the Merge queue column opens a centred popup, at most 80 × 30, for the repository of
   the focused tab. Periods: today (since local midnight), this week (since Monday), this month
   (since the 1st). `←/→` switch period, `h/l` select a bar, `b` opens GitHub, `r` refreshes,
   `Esc` closes.
2. The y-axis is the count of removals with reason `failed_checks`, red eighth-block bars, 2 or
   3 round ticks; x spans the whole calendar period (bars still to come stay empty), at the
   finest of 1h, 3h, 6h, 12h, 1d whose bar count fits the plot, with 4 or 5 date labels.
3. Totals: queued (added events), merged, kicked, kick rate (kicked ÷ queued), removed
   otherwise (every reason but `failed_checks` and `merged`), and kicked, then merged unchanged.
4. Timeline events through `gh` are the only source; the window is split so each search stays
   under 1,000 results. A cache in memory per repository and period, for the session.
5. Loading: harbour's `█▓▒` patch sweeping over `░` in the accent colour, with progress.
6. `--demo` gets invented `acme/*` history.

Taken by the builder (the owner asked for the smallest reversible choice, written down):

7. **"Merged" counts `MergedEvent`s**, the event the query asks for; on a merge-queue base it
   matches the `merged` removals one for one.
8. **"Kicked, then merged unchanged" counts pull requests** with a `failed_checks` removal in
   the period (or the bar) followed by a merge with no `PullRequestCommit` committed and no
   force-push between that kick and the merge; the merge may fall after the period. A commit's
   time is its `committedDate`, so an old commit pushed after the kick is not seen as new.
9. **`b` opens the pull request kicked last** in the selected bar, or in the period with no bar
   selected. GitHub has no page or search that lists "kicked" pull requests, and a search by
   update time would list every pull request touched then. No kick: the footer says
   `no pull request was kicked then`.
10. **A reading is kept until `r`.** Reopening the popup or coming back to a period shows the
    last reading with the time it was read; `r` reads it again. A new day, week or month is a
    new period start and so a new reading. Rereading only the open bucket waits for the cache
    on disk.
11. **`Esc` clears a selected bar first, then closes**, one thing per press as in Normal mode;
    `q` closes too and never quits from the popup. Other keys do nothing.
12. **`←/→` stop at the ends** (today, this month) instead of wrapping.
13. **The help shares `L`'s line**: `L/H  log of the failed step / merge queue health`, as
    `y/Y`, `r/R` and `?/c` share theirs, so the help still fits 18 rows.
14. **`H` elsewhere** says `H opens from the Merge queue column`; on a repository GitHub
    answered has no queue it says `<owner>/<repo> has no merge queue`; before the queue's first
    answer it uses the configured `[[repo]]` name, and with no `[[repo]]` and no answer yet it
    says `the merge queue has not loaded yet`.
15. **Local time is the offset conveyor started with** (`utc_offset_secs`), as the footer clock
    reads it; a DST change during the session shifts the buckets by an hour.
16. **Loading replaces the chart** rather than filling it from the right as windows land; the
    totals show once the whole period is read.

## Design

- `src/sources/queries/health.graphql` and `sources::health::fetch_health(gh, repo, since, now,
  progress)`: windows start as one, `updated:>=<since>`; the first page of a window reads its
  `issueCount`, and one over 1,000 splits the window in two halves by time (the newer keeping
  `>=`), down to a minute; then each window is paged by cursor, at most 10 pages. Pull requests
  are deduplicated by number (a boundary is inclusive on both sides). `progress(done, total)`
  after every call: total is the calls made plus the pages each window still owes plus one per
  window not read yet. Each call is a read with the 30 s deadline, under the spawn lock.
- `model::health`: `Period` (start and end from a time and an offset), the page parser
  (lenient: an unknown event type or a missing time is skipped), `Event`s per pull request,
  `totals(pulls, from, to)`, the buckets and the last kick of a span.
- `app`: `Mode::Health(HealthView { key, bar })`, `HealthKey { repo, period, since }`,
  `App::health: HashMap<HealthKey, Reading>` (`Loading { done, total }`, `Ready { pulls, at }`,
  `Failed`). `Request::Health(key)` goes to one worker that reports progress
  (`Input::Health(key, News::Progress | News::Read)`); a result lands under its own key, so a
  period switched away from still fills its cache.
- `ui::health`: the popup over the body, the period bar, the chart (y ticks, bars, axis, the
  selected bar's `▲`, labels), the scope line, the totals flowed into the width, the hint.
- Demo: `demo::health` builds about 750 pull requests over the last 35 days from `now`, with a
  flaky spell, for `acme/webapp` only; any other repository answers no pull request.

### States: what the popup shows

| State | Popup |
| --- | --- |
| first open of a period | loading animation, `reading pull requests…` |
| progress known | `reading pull requests… 3/14` |
| read, no event in the period | zero totals, empty bars, ticks `0` and `1`, kick rate `–` |
| queued is 0 but kicks exist (queued before the period) | kick rate `–` |
| read, events | bars, ticks, labels, totals for the period |
| a bar selected | `▲` under it, the scope line names the bar, totals of that bar |
| the bar after now | not selectable: `l` stops at the bar holding now |
| period switched while another loads | the other keeps loading; its result fills its own cache |
| `r` while loading | nothing more is sent |
| `r` on a reading | loading again, then the new reading |
| a call fails (rate limit, offline, timed out) | red `could not read: <gh's reason>`, wrapped; `r` tries again |
| the worker panics | the same line with `crashed: <msg>` |
| a window still over 1,000 at one minute | read up to 1,000; counts may be low (known limit) |
| a pull request with more than 100 of these events | its last 100 are read (known limit) |
| a pull request updated during the read | may move between windows: read twice (deduplicated) or missed |
| reason `null` or one not seen before | counted as removed otherwise |
| day rolls over while open | the popup keeps the period it opened; reopening reads the new one |
| repository without a merge queue (struck tab) | `H` refuses in the footer |
| `H` outside the Merge queue column | footer: `H opens from the Merge queue column` |
| `--demo`, `acme/webapp` | invented history; `b` refused by the demo opener |
| `--demo`, any other repository | zeros |

### Outside reads

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| GitHub search and timelines through `gh` | `gh` missing, not signed in or offline: the failure line | events land while the windows are read: a pull request can be counted in two windows (deduplicated) or none | the rate limit, with the other columns: about 1 point per call, 14 calls for a month |
| the local offset | 0 in tests, `chrono::Local` at start | DST during the session shifts the buckets | none |

### Text drawn

| Case | 80 × 30 | 40 columns | CJK repository name |
| --- | --- | --- | --- |
| title `merge queue health · <owner>/<repo>` | whole | clipped by the border (no `…`) | clipped by the border |
| period bar | whole | whole (31 cells) | n/a |
| chart | about 66 plot columns: today 24 × 1h, week 56 × 3h, month 62 × 12h | coarser bars; `too narrow for the chart` when even 1d does not fit | n/a |
| totals | two lines | flowed over four lines | n/a |
| hint | one line | wrapped | n/a |

## Tasks

1. The plan, `PLAN.md`, `plans/metrics.md` (and rows 78, 79 backfilled).
2. `model::health`: periods, the page parser, totals, kicked then merged unchanged.
3. `sources::health::fetch_health`: windows, split, pages, progress, the query.
4. `H` opens the popup, the request, the reading cache, the worker and its progress input.
5. Draw: loading, failure, chart, ticks, labels, totals, narrow width.
6. Keys in the popup: periods, bars, `b`, `r`, `Esc`, `q`.
7. The demo's history.
8. Help line, README, guides, the screenshot `shoot`, the fragment.

## Outcome

- Built as planned: `H` on the Merge queue column, three periods, the chart, the totals, `h/l`,
  `b`, `r`, `Esc`/`q`, the windowed search with progress, the loading patch, the cache per
  repository and period start, the demo history and `docs/queue-health.png` (this week, since
  the screenshot is taken at whatever hour the script runs and today can be nearly empty).
- Decisions 7 to 16 above were taken by the builder under the owner's "smallest reversible
  choice" rule; each is one place in the code (`model::health::totals`, `App::open_kick`,
  `App::health_key`, `ui::help::KEYS`).
- The model, the source, the app and the popup shipped as one commit: `tests/dead_code.rs`
  refuses a `pub` item only tests call, so a parser with no caller could not land on its own.
- The title is clipped by the popup's border, not cut with `…`: ratatui clips a block title to
  its width, so the planned test for a wide or CJK name could not fail and was dropped.
- The plot width is worked out in the draw before the bars by one loop that widens the tick
  labels until the tallest bar at the step the rest of the width allows fits them; it is written
  to `App::health_plot`, through which `App::health_bar` clamps the selected bar.
- Review: three `/code-review` rounds, the third clean. Round 1 reserved `H` in `[ui.keys]`
  (a fragment bullet says so), clamped the bar to the chart, held `h/l` until a reading and
  split `too short` from `too narrow`; round 2 replaced the two-pass plot width with the loop,
  bucketed kicks in one pass and let `Esc` skip a hidden bar; the minors after it dropped date
  labels past the period's end (a February's `Mar 1`) and the readings of a past period start.
- Dropped in round 2: commit times carrying an offset; GitHub's GraphQL answers them in UTC.
- Accepted limits went to `docs/known-limits.md`: the last 100 events per pull request, 1,000
  pull requests a minute, a pull request missed while it moves between windows, the offset
  across DST.

## Hurdles

- `test-seam` `tests/dead_code.rs` kept the model, source, app and popup from landing as
  separate tasks, so tasks 2 to 6 shipped as one commit → none
- `design` The first draw counted bars from the plot width of the previous frame, so the first
  reading of a period read `too narrow for the chart` → code
- `test-seam` The demo's first hash lined kicks up with the hours that queue nothing, so the
  last day showed no kick → code
- `test-seam` A test for a wide repository name could not fail, since ratatui clips block
  titles itself → none
- `review-loop` Round 1 found the states the plan's table missed: a popup that narrows under a
  selected bar, `h/l` while reading or after a failure, a popup too short for a bar, and `H`
  free to bind as a tab key in `[ui.keys]` → code
- `review-loop` The plot width took two rounds: two fixed passes could settle on a step whose
  tick labels were wider than the ones that set the width (a month at 34 columns clipped its
  last day); it became one loop that widens the labels until they fit → code
