# Phase 94: merge queue health remembers months that have ended (#207)

## Context

Issue #207, the owner's. Every session reads every health period from GitHub again, last year in
full, although nothing in an ended month can still change. Ended UTC months are kept on disk and
GitHub is asked only for the part that can still move; `R` in the health popup drops a period's
months and reads it whole again. Phase 95 is a sweep phase the owner runs himself.

## Verified facts (2026-12-03, at `d8d9ed6`)

- `worker::read_health` builds one `Search { repo, since, until, now }` from the `HealthKey` and
  calls `fetch_health`, which returns `Ok(None)` when abandoned and every pull request found
  otherwise. `until` is set only for last year (`created:<=` its end).
- A window still over the 1,000-result cap at a minute (`Window::split` answers `None`) is read
  to its tenth page and its remaining pull requests are dropped without a trace.
- `totals`, `last_kick` and the chart's `kicks` keep events by their own times, so events of a
  pull request outside the period change nothing; `merged_unchanged` reads the events after a
  kick whatever their time, so a pull request's events must be merged per number.
- `log::path` gives up on a relative `XDG_STATE_HOME` and a non-absolute `HOME`.
- The popup's keys are not in `ui::help::KEYS`; its hint line is `HINT` in `src/ui/health.rs`.

## Decided

Given by the issue and the orchestrator: everything under "What would help" in #207.

Decided by the builder:

1. **Months are UTC calendar months**; a month is "closed" once its end is at least 24 hours
   before the reading's `now`.
2. **The cached prefix.** From the UTC month holding the period's start, each closed month whose
   file loads is taken from disk, in order, up to the first that does not or the first open one.
   GitHub is asked from the end of that prefix. A gap ends the prefix: a search on
   `updated:<a>..<b>` misses a pull request updated again after `b`, so a month after a gap can
   only be reused by reading from the gap on, which rewrites it anyway.
3. **The first month is read whole when it can be written now**: it ended `SETTLE` (7 days) ago
   and the cache can be written (review round 6; widening a month not writable yet repeated every
   reading). Until then the search starts at the period's start and that month is not written.
   A period whose local start falls inside
   a closed UTC month (this year at UTC+2 starts at 22:00 on 31 December) searches from that
   month's first second, so the month is written and every later session reuses it. While the
   first month is still open (today, this week inside one month, this month at UTC or a negative
   offset) the search starts at the period's start as before. A period whose start falls in the
   month before (this month at a positive offset, this week across a month boundary) reads that
   whole UTC month once, until it is on disk: the price of writing it (review round 1).
4. **A closed period's `created:<=` bound is rounded up** to the end of the UTC month holding the
   period's end once that month is closed, so its last month is read whole (at UTC+2 last year
   ends at 22:00 on 31 December). While that month still runs (at UTC-5 last year ends at 05:00
   on 1 January) the bound stays the period's end, so the pull requests created this January are
   not read (review round 1).
5. **What a complete reading writes**: every closed month that starts at or after the search's
   start and ends at or before its `created:<=` bound, each file holding the events whose own
   time falls inside the month, per pull request number. Nothing is written by a reading that was
   abandoned, failed, or had a window over the cap at a minute (`Found::whole` false).
   Before writing, one more search for `updated:>=<the reading's start>` (same bound) is merged
   in: a pull request updated while the windows were read can move from an older window not yet
   read into a newer one already read, and would otherwise be missing from a month written for
   good. When that search fails, is abandoned or is not whole, nothing is written and the reading
   is shown as it is (review round 1).
6. **Cached and live pull requests merge by number**, their events deduplicated by time and kind
   and sorted, so a kick in a cached month and its merge in the live part still count as merged
   unchanged. A cached pull request's link is `https://github.com/<owner>/<repo>/pull/<N>`, as
   `model::builds` builds one; a live one keeps GitHub's.
7. **The file** is `{"version": 3, "pulls": [{"number": N, "base": "main", "events": [{"kind":
   "kicked", "at": "<RFC 3339>"}]}]}`. `VERSION` is bumped by hand with any change to the health
   query, its parser or what a file keeps; a file of another version is ignored and read again
   from GitHub, which rewrites it. A month keeps the whole timeline and the base of every pull
   request with an event in it (review round 4, after #212 made the totals read a stay's end,
   the merge after a kick and the add before a merge, any of which can fall in another month).
   A pull request read only from disk is closed (`open` false): an add of a written month always
   has its end (decision 12), so `open` only decides adds the live part reads, which carry their
   own state.
8. **`R`** shows `y/n: re-read <period> from GitHub, dropping its cached months?` in place of
   the hint line, not dimmed, the keys first so a narrow popup never cuts them (review round 2);
   `y` deletes the files of every UTC month the period overlaps and reads it
   (`Request::RereadHealth`), any other key cancels and does nothing else. `R` does nothing while
   the period is reading, as `r`. The files are deleted by the health worker
   (`worker::reread_health`), after any write in flight, so a write cannot put them back (review
   round 4).
9. **No cache** in the demo, or when neither an absolute `XDG_CACHE_HOME` nor an absolute
   `HOME` gives a base; an empty `XDG_CACHE_HOME` counts as unset.
10. Accepted (from the issue): a pull request deleted, or a repository transferred, after its
    month was written still counts there. At a negative UTC offset last year overlaps the first
    hours of this January, so in January and on 1 February it still asks GitHub for those hours.
11. **The reading never waits for the months to be written** (review rounds 2 and 6): the
   health worker answers `News::Read` and hands a `worker::Writing` to its own writer thread in
   `main`, which runs the search for pull requests updated meanwhile and the writes
   (`worker::write_health`, `Keep::write`), so a request never queues behind a write's rate-limit
   waits. The write is not stopped by stepping to another period, only by quitting or by a new
   request for the same key (`App::health_asked`, a `HealthAsked` counted per key, so another
   key never cancels it). `forget` and a write's last check and stores share the cache's lock,
   so a write never lands after `R` deleted the files.
14. **A month file is written to a temporary file beside it and renamed over it** (review round
   6), so a reader never sees half a file and a link planted at its name is replaced, not
   written through.
12. **A month is written once it settled** (review round 4): while an open pull request's add in
   it has no end yet, or its kick no merge or push after it, the month is left to a later reading,
   since a closed period read wholly from disk would never see what followed. After `SETTLE`
   (7 days past the month's end) it is written anyway, so one abandoned kicked pull request does
   not stop every later month from being kept.
13. **The search for pull requests updated meanwhile starts `MOVED_MARGIN` (5 minutes) before the
   reading's start** (review round 4): GitHub's search index can lag an update by a minute or
   so, so a pull request updated just before the reading began can be missing from both of the
   windows it moved between.

## Design

`src/sources/health_cache.rs` holds `HealthCache` (the root directory) with `load`, `store` and
`forget`, the UTC `Month`, and `read_cached`, which plans a reading (prefix, search start,
bound), calls `fetch_health` for the live part, writes the closed months of a whole reading and
merges. `fetch_health` returns `Found { pulls, whole }`. `worker::read_health` calls
`read_cached` with `Pacing::cache`, `None` in the demo.

```mermaid
flowchart LR
  K[HealthKey] --> P{closed months on disk?}
  P -- prefix --> D[(health/owner/repo/yyyy-mm.json)]
  P -- from the prefix's end --> F[fetch_health]
  F -- whole --> W[store closed months]
  W --> D
  F --> M[merge by number]
  D --> M
  M --> R[News::Read]
```

### States of a month file

| State on disk | What the reading does | What the popup shows |
| --- | --- | --- |
| Missing | reads the month from GitHub, writes it when whole and closed | the period, as today |
| This version, parses | takes it, asks GitHub nothing for it | the period, sooner |
| Another version | ignored, read from GitHub, rewritten | as missing |
| Unreadable or not JSON | ignored, read from GitHub, rewritten (a write that fails is a no-op) | as missing |
| Written for a month not yet closed | never: only closed months are written or read | none |
| Deleted by `R` | read whole from GitHub, written again | the period read again |

### States of a reading

| Reading | Months written |
| --- | --- |
| Complete, every window under the cap | every closed month it covered whole |
| Abandoned (a newer read asked for) | none |
| Failed (any failure, the rate limit's fifth wait included) | none |
| A window over 1,000 at a minute | none |
| Every month of a closed period on disk | none, and no call |
| Complete, but the search for pull requests updated meanwhile fails | none |
| Complete, the user steps to another period during the write | as complete |
| Complete, `r` or `R` on the same period, or quit, during the write | none |
| Complete, a request for another period while the write runs | as complete; that request answers at once |
| Complete, first month ended under 7 days ago or the cache not writable | none for that month; read from the period's start |
| Complete, an open pull request's add unended or kick unfollowed in a month | not that month, until 7 days after it ended |

### What it reads from outside conveyor

| Thing read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `XDG_CACHE_HOME`, `HOME` | `~/.cache`; neither absolute: no cache, everything from GitHub | read at start only | none |
| A month file | read from GitHub | a file replaced while read is ignored if it no longer parses | two conveyors write the same complete month: the last write wins, both hold the same events |
| The directory | created `0700`, files `0600`, since both name repositories | none | `conveyor` and `conveyor-dev` share it, same version or ignored |

### Drawn text

| Case | What shows |
| --- | --- |
| Narrowest popup | the hint, with `R re-read`, wraps to two lines as before; the question wraps too |
| CJK text | none drawn: the question holds the period's label, fixed ASCII |

## Tasks

1. `fetch_health` returns `Found { pulls, whole }`; a window over the cap at a minute makes it not
   whole.
2. `health_cache`: the path (`XDG_CACHE_HOME` rules), `store` and `load` (version, `0600`,
   unreadable ignored), `forget`.
3. `read_cached`: the prefix, the live search, the margin's both edges, local edges inside a UTC
   month, a partial reading writing nothing, the merge by number; wired through
   `worker::read_health` and `main`, none in the demo.
4. `R`: the question, cancelled and confirmed; the hint line.
5. Docs: `src/sources/AGENTS.md`, `src/app/AGENTS.md`, `src/ui/AGENTS.md`, `docs/known-limits.md`,
   `docs/queue-health.png`, the fragment.

## Outcome

- `src/sources/health_cache.rs` keeps ended UTC months under
  `$XDG_CACHE_HOME/conveyor/health/<owner>/<repo>/<yyyy-mm>.json`; `worker::read_health` reads
  through `read_cached`, and `fetch_health` returns `Found { pulls, whole }`.
- `R` in the health popup asks before dropping the period's months; `y` sends
  `Request::RereadHealth`, which `main` turns into `HealthCache::forget` and a reading. The hint
  line shows `R re-read`; `docs/queue-health.png` rerendered.
- Tests: `tests/fetch/health_cache.rs` (path, store, load, version, `0600`, forget),
  `tests/fetch/health_months.rs` (the split reading, both edges of the margin, local edges inside a
  UTC month, partial readings writing nothing, another version), `tests/fetch/health.rs` (the
  worker writes), `tests/health/reread.rs` (`R` cancelled and confirmed).
- Not tested end to end: the `main` wiring of `forget` and the demo's missing cache (`!demo`).

## Hurdles

- `review-loop` round 1 found that a pull request moving between search windows mid-reading
  would be missing from a month written for good, and that last year's rounded bound read every
  pull request created in a January still running → code
- `review-loop` round 2 found that a month file dropped the merge after a kick when it fell in the
  next month, and that a whole reading waited for its second search before it showed → code
- `review-loop` round 4, after #212 changed the totals, found that month files had to keep whole
  timelines and bases, that a write could be cancelled by stepping away or race `R`, and that a
  month could be written before a kick in it was followed → code
- `review-loop` round 6 found that a write held the health worker through its rate-limit
  waits, that widening to a month that could not be written yet repeated every reading, and that
  one global request counter let another key cancel a write → code
