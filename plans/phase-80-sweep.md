# Phase 80: the sweep of phases 70 to 82

## Context

Issue #154, opened by the `sweep` workflow once phase 79 merged; #150 asked for the sweep before
phase 75, which no phase opened. Phase 80 is a multiple of 5, so it is the sweep (see "The sweep"
in `docs/process.md`), run with the `sweep` skill after phases 81 and 82 shipped at the owner's
request: gather with `scripts/sweep-report.sh 70`, read every Outcome and Hurdles in its range,
analyse, propose, and apply what the owner takes.

## Plan

1. Gather: the report from phase 70 (B + 1 of the phase 70 sweep), the Outcome and Hurdles of
   phases 70 to 82, the phase 70 sweep, and the empty metrics cells read from GitHub.
2. Analyse and propose; the owner decides each proposal.
3. Apply what was taken, add the `PLAN.md` rows for 75 and 80, and backfill the metrics.

## Outcome

### Sweep

Phases 70 to 82. Read: the report of `scripts/sweep-report.sh 70` (61 hurdles: review-loop 24,
test-seam 17, process 5, ci 4, design 4, tooling 4, api-shape 3; 21 `→ none`), every Outcome and
Hurdles of phases 70 to 82, the phase 70 sweep and `plans/metrics.md`. There is no phase 75: no
phase took it, and this sweep reads its range. The owner took one of four proposals on
2026-12-02.

- `ship.sh` was replaced by plain `git` by owner override in 78, 79 and 82: under load its
  nextest run alone took 250 to 293 s, and in 82 three ships in a row failed on timing tests in
  `tests/github/` the branch did not touch, so pushes went without the scrub checks unless run by
  hand → [#163](https://github.com/piacsek/conveyor/issues/163) (measure and cut its time) and a
  rule in `scripts/AGENTS.md` (the checks an override still runs before each commit and push).
- Review rounds found states over time that the plan's tables did not list (81: a bar selected
  before a resize, `h/l` while reading; 82: a read queued for every period passed, leaving and
  coming back while loading) → declined: proposed as a key-sequence table in plans, not taken.
- A fix the orchestrator dictated reversed a behaviour the previous phase decided (82 round 1
  undid 81's "a period left while it reads still fills", and round 3 undid that) → declined:
  proposed as a rule to name the reversed decision, not taken.
- Timing tests in `tests/github/` failed ships and CI under load, `→ none` twice (72, 82) →
  declined as its own rule: proposed as nextest retries, not taken; #163 lists it among the
  candidates for the ship's time.
- `→ none` that stay declined: the GitHub Actions outage (82) is outside the repo; a screenshot
  age of `2s ago` (72), a GIF instead of video (73) and the ratatui title clip (81) happened once.
- Rules of the phase 70 sweep that held: "a test must be able to fail for the bug it names"
  caught the tests that could not (74, 77, 78, 81), and "two strikes, then redesign" was used in
  78, 79, 81 and 82.
- Metrics: review rounds per phase 2, 1, 2, 1, 1, 2, 1, 4, 3, 3, 5 (70 to 82, no 75 or 80),
  up since phase 78, the first in the `/code-review` flow; the reviewer's tokens per round stay
  between 105,622 and 209,185. Builder figures are not comparable: their counters restart on
  resume. Phase 82's 3h14m29s to the clean review includes a GitHub Actions outage and a paused
  session.
- Process drift: phase 78's plan was written by a session that stopped before committing; no
  other phase skipped a step of the autonomous flow.

## Hurdles

- `process` Phases 81 and 82 ran before this sweep at the owner's request, so it read 70 to 82 and phase 75 has no phase → none
