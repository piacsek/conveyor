# Phase 95: the sweep of phases 83 to 99

## Context

Issue #219, opened by the `sweep` workflow once phase 94 merged. Phase 95 was skipped on purpose
while phases 96 to 99 shipped; the owner then asked for the sweep as phase 95, run as the last
task of an orchestrated run after phase 99. The owner's answer replaces the skill's questions:
every finding becomes a GitHub issue or is declined here with its reason, and no rule changes.

## Plan

1. Gather: `scripts/sweep-report.sh 83` (B + 1 of the phase 80 sweep), the Outcome and Hurdles
   of phases 83 to 99, the phase 80 sweep, and the empty metrics cells read from GitHub.
2. Analyse, then open one issue per finding or decline it with its reason.
3. Add the `PLAN.md` rows for 85, 90 and 95, the `plans/metrics.md` row for 95, and backfill
   phase 99's ready, merged and released cells.

## Outcome

### Sweep

Phases 83 to 99. Read: the report of `scripts/sweep-report.sh 83` (56 hurdles: review-loop 20,
test-seam 9, api-shape 8, design 6, process 6, tooling 6, ci 1; 19 `→ none`), every Outcome and
Hurdles of phases 83 to 99, the phase 80 sweep and `plans/metrics.md`. There are no phases 85
and 90: both were skipped on purpose, and this sweep reads their ranges. The owner asked for
every finding as an issue and no rule change, on 2026-12-12.

- Review rounds found states of GitHub, kubectl or Argo CD that the plan's state table did not
  list, one or two per round, in 83, 84, 86, 88, 92, 94 and 99; five loops (83, 84, 86, 87, 92)
  closed at the owner's three-round limit with shoulds left as issues. Every one of these plans
  had a state table → [#243](https://github.com/piacsek/conveyor/issues/243).
- The watch (83, 86, 99) and merge queue health (84, 89, 94, 96) took most follow-up issues
  after they shipped, eight and seven of them → [#244](https://github.com/piacsek/conveyor/issues/244).
- Facts about GitHub, `gh` and `kubectl` in the issue turned out wrong and were caught only by
  review or a live capture (84, 86, 91, 92, 99) → [#245](https://github.com/piacsek/conveyor/issues/245).
- Merge queue and Argo CD answers could not be captured, `→ none` three times (86, 88, 99) →
  [#246](https://github.com/piacsek/conveyor/issues/246).
- Showing a test red took manual breaks of the code, some of which proved nothing, `→ none`
  four times (87, 88 twice, 92) → [#247](https://github.com/piacsek/conveyor/issues/247).
- `scripts/screenshots.sh` rewrote images the change did not touch, `→ none` twice (89, 98; 92
  left one out) → [#248](https://github.com/piacsek/conveyor/issues/248).
- A phase started under a number taken or held for a sweep (83, 86, 98) →
  [#249](https://github.com/piacsek/conveyor/issues/249).
- `plans/metrics.md` rows lack the orchestrator's context (89 to 93) or every review and token
  figure (94, 96, 97) → [#250](https://github.com/piacsek/conveyor/issues/250).
- Pushes went without `ship.sh` by owner override in every phase from 83 to 98 whose Notes say
  (96 has none; 87's hurdle `→ none`), and running only the touched tests let a break reach CI (83) or the full run (92)
  → declined: #241 (closing #163) made `ship.sh` run only `cargo fmt` and the scrub checks, with
  CI as the test gate, and phase 99 shipped through it. The phase 80 rule in `scripts/AGENTS.md`
  held: every override's Notes name the checks it ran.
- Sweeps 85, 90 and 95 were skipped, so this one read seventeen phases → declined: the owner
  skips or runs sweeps by hand on purpose (#145, closed as not planned). By "The sweep", a phase
  100 sweep (#238) would read from phase 100.
- Wide characters broke the k9s splash and its test (87, two hurdles) → declined: one phase,
  fixed in code.
- `→ none` that happened once stay declined: a method name colliding with the toolchain's (89),
  narrow-card tests needing a low `min_column_width` (91), a chart title read literally (96).
  The `audit` advisories (98) happened once and were fixed in code.
- Rules that held: the push checks its pull request still merges (84's rule, no hurdle about it
  since); "two strikes, then redesign" was used in 83, 86, 87 and 89.
- Metrics: review rounds per phase 3, 3, 3, 3, 2, 3, 2, 3, 1, then 94 and 96 unknown (their
  hurdles and outcome name a round 6 and a round 2), 97 1, 98 1, 99 3 (83 to 99, no 85, 90 or 95): flat
  at the owner's limit, down to 1 for changes that only draw (93, 97, 98). The reviewer's tokens
  per round stay between 81,857 and 170,890, below the phase 80 sweep's 105,622 to 209,185.
  Start to release runs from 26m20s (93) to 3h46m15s (94), median about 1h06m, with no trend.
  Builder figures are not comparable: their counters restart on resume. The orchestrator
  session shared by 83 to 88 grew from 107,431 to 356,858 context; 98 and 99 started fresh near
  92,155 and 101,196, too few values for a trend.
- Process drift: phase 88 ran its tests first after the code (in #247), and the metrics rows of
  94, 96 and 97 skipped the review figures (in #250); no phase skipped the worktree or the row.

## Hurdles

- `tooling` `scripts/sweep-report.sh` with no argument starts at 81, after the last sweep phase's number, and `docs/process.md` and the skill say to pass B + 1 "until #145 lands", but #145 was closed as not planned; the range was passed by hand → none
