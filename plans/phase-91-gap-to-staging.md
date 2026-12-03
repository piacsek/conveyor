# Phase 91: how long each environment has been behind, and how far production trails staging (#176)

## Context

Issue #176, the owner's: a Deployed card says only `↓N` builds behind `main`. The marker grows
the age of the oldest merge the environment lacks, and, from the second environment of a
`[[repo.deploy]]` on, its gap to the one listed before it: `↓4 uat · ↓21 · 5h`. Phase 90 is
skipped on purpose: no sweep this run. Phase 89 is built in parallel by another builder.

## Verified facts (2026-12-03, at `9750974`)

- `Context::behind_main` is the deployed sha's index in the deploy repository's Main builds
  (newest first, by run number); the age comes from the build at `N - 1`.
- A Deployed tab is one `[[repo.deploy]]` of one `[[repo]]`, and its rows come in the order of
  its `[[repo.deploy.env]]` list (`Order::AsFetched`), so rows of different repositories never
  share a tab.
- `deployed_row` draws the marker in `card()`'s right-hand slot; `text::age` gives `45m`, `3h`,
  `2d` as the cards already do.
- The demo's `api` runs dev at main, staging `↓1` and prod `↓3`: prod shows `↓2 staging · ↓3 ·
  2h` with no change to the demo data.

## States

| This env | Env listed before | Marker |
| --- | --- | --- |
| at main | any | `at <branch>` |
| position unknown | any | nothing |
| `↓N`, first in the list | none | `↓N · <age>` |
| `↓N`, behind the one before by `G` | `↓M`, `M < N` | `↓G <env before> · ↓N · <age>` |
| `↓N`, level or ahead | `↓M`, `M >= N` | `↓N · <age>` |
| `↓N` | position unknown | `↓N · <age>` |
| `↓N` | failed to read (`✗`), last known sha kept | `↓N · <age>`: the sha before is stale, so no gap is stated |
| `↓N`, build at `N - 1` has no `created_at` | any | the age is left out |
| `↓N`, the env before hidden by the filter | `↓M` | the gap still shows: it follows the list, not the screen |

## Narrow cards and wide names

The marker keeps the environment's name whole: it is the longest of the full marker, the
marker without the gap, and `↓N` alone that fits beside the name, icons included; `↓N` always
stays. A CJK name counts its display width, as `card()` does.

## Decided

1. The gap is computed over the tab's rows, not the visible ones, so a filter does not move it.
2. No new key, no config key: the order of `[[repo.deploy.env]]` is the promotion order.
3. `kind: feat`, as the issue says.
4. The age is read from the run's `created_at`, not `run_started_at` as the issue says: GitHub
   resets `run_started_at` on a re-run, and `f` reruns the newest main build, which is the
   missing one for a `↓1` environment, so its age would read minutes (review round 1).

## Outcome

- Deployed cards read `↓N · <age>` behind main, and `↓G <env before> · ↓N · <age>` when behind
  the environment listed before them; narrow cards drop the gap, then the age.
- `Context::missing_since` gives the creation of the oldest build an environment lacks, from the
  run's `created_at` (`Build::created_at`, also in the demo runs);
  `ui::rows::Position` carries the position, the age and the gap to `deployed_row`.
- Review round 1: the age moved from `run_started_at` to `created_at`, which a re-run keeps;
  `App::behind_main`, orphaned by the change, was deleted.
- Review round 2 was clean (no must or should). Its minors were fixed after it without a new
  round: no gap after a row that failed to read, since its sha is only the last known one; the
  guide bullet cut to one reason; a test name that said "started". Declined: the gap to an
  environment at main (`↓1 dev · ↓1`), which the issue specifies.
- Tests: `tests/deployed_marker.rs`, a line in `tests/demo.rs`. `docs/details.png` rerendered from the demo data.

## Hurdles

- `test-seam` Below `min_column_width` per column the layout shows one column at full width, so the narrow-card tests set `min_column_width` low to get narrow cards side by side → none
- `api-shape` The issue named `started_at`, which GitHub resets on a re-run; review round 1 caught it and the age moved to `created_at` → code
