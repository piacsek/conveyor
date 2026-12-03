# Phase 89: merge queue health totals as a tree, with an Insights section (#168)

## Context

Issue #168, the owner's. Under the merge queue health chart the totals flow left to right
(`figures` and `flow` in `src/ui/health.rs`), so the numbers run together and the one that
matters most, kicked pull requests that later merged unchanged, sits at the end of a sentence.
Phase 90 is skipped on purpose: no sweep this run.

## Verified facts (2026-12-03, at `9750974`)

- `Totals` (`src/model/health.rs`) holds `queued`, `merged`, `kicked`, `removed` and
  `unchanged`; `rate` formats `kicked / queued` to one decimal (`42.9%`), `None` when `queued`
  is 0. `rate` has no other caller than `figures` and two tests.
- `unchanged` counts pull requests, `kicked` counts kick events.
- `chart` builds the tail (blank line, scope, totals) first and gives the chart what is left;
  the lines past the popup's height are cut from the bottom.
- The demo's year (the `queue-health` screenshot, `l H` then four `Right`) and month already
  hold kicked pull requests merged unchanged (`tests/demo.rs`).

## Decided

Given by the issue and the orchestrator:

- The tree and the `Insights` section of the issue, labels left, counts right-aligned in one
  column, percentages of `queued` right-aligned in another, `–` with `queued` 0.
- The heading's lightbulb is U+F0EB under `[ui] icons = "nerd"`, `*` otherwise.
- No kicked pull request merged unchanged: no section, and the chart gets the lines back.
- The smallest option where the issue leaves room.

Decided by the builder:

- The columns are three spaces apart, as the issue's example; the queued row has no percentage.
- `Totals::rate` becomes `Totals::percent(count)`, the same formatting for any count over
  `queued`, so each branch uses it.
- One pull request reads `1 kicked pull request merged unchanged: the checks that kicked it
  were likely flaky`; more read as the issue's line.
- The heading and the insight are not styled; a blank line sits between the tree and the heading.
- The insight wraps to the width less its two-space indent, every line indented.
- In a popup narrower than the tree, the labels are cut with `…` first, so the counts and
  percentages stay on screen; the whole line is cut only when even they do not fit.
  A label keeps at least one cell, so the `…` always shows (round 1).
- The `Insights` section is drawn only when it leaves the chart its axis, its dates and one
  row, and when the insight has room to wrap; otherwise it is left out whole, never cut
  mid-sentence and never a heading alone. When no chart fits, `too short for the chart` may take
  the spacer line above the hint (rounds 1 and 2).
- The plot's rows are rounded down to even from 4 when the top is even, so the half tick shows
  whether or not the section takes lines; an odd count that would gain nothing keeps its rows
  (rounds 1 and 2).
- Declined: a branch's percentage over 100%, or `–` beside a count, in any span; the issue makes
  each a share of `queued` and accepts branches that do not sum to it (rounds 1 and 2).
- Declined: the section follows the selected bar, so it comes and goes with `h`/`l` and the
  chart's height shifts, and a popup too short for it shows no unchanged count, since the chart
  keeps priority (round 2). Both declines are in `docs/known-limits.md`.

## Design

`chart` builds its tail as: blank line, scope, the four tree lines, then, when `unchanged` is
above 0, a blank line, the heading and the wrapped insight. The chart takes what is left, as
before, so it shrinks first and the bottom of the tail is cut only when no chart row is left.

### Drawn text

| Case | What shows |
| --- | --- |
| `queued` 0 | each branch's percentage is `–` |
| Popup narrower than a tree line | the labels are cut with `…`, counts and percentages kept |
| Popup narrower than the insight | the insight wraps, each line under the two-space indent |
| CJK text | none drawn: every label is fixed ASCII and box-drawing text |

## Tasks

1. The tree replaces the flowing totals (tests in `tests/health/open.rs`), percentages and `–`
   for `queued` 0; `Totals::percent` replaces `rate`.
2. The `Insights` section, plain and nerd lightbulb, absent with nothing merged unchanged,
   wrapped when narrow; the chart's priority kept.
3. Docs: the health bullet of `src/ui/AGENTS.md`, `docs/queue-health.png`, the fragment.

## Outcome

The flowing totals are gone: `tree` lays out `queued` and its three branches with counts and
percentages (`Totals::percent`, which replaces `rate`) in right-aligned columns, and `insights`
adds the section when a kicked pull request merged unchanged. The chart keeps taking what the
tail leaves, so the insights cost it two to three rows and it gets them back without them. The
demo's year already held such pull requests, so `docs/queue-health.png` shows the section with
no change to the demo data; `docs/demo.gif` never opens the popup and was not rerecorded.

Review took three rounds of `/code-review`. Round 1 found the insight cut mid-sentence in a
short popup, round 2 the section taking the rows of a chart that fit without it; both were
redesigned into the fit rule in Decided. Round 3 was clean, and its nits (the odd-rows test
reaching its guard, a popup too narrow for the chart keeping room for the section, the README's
Nerd Font wording) were fixed without a new round. The declined findings, percentages past 100%
or `–` in any span and the section coming and going, are in `docs/known-limits.md`.

## Hurdles

- `tooling` `share`, the first name for `Totals::percent`, collided with the toolchain's `Clone::share`, so the first red run was a compile error about the wrong method → none
- `review-loop` The longer tail left the chart an odd 11 rows at 34, which drops the half tick; the build moved the y-axis test to 30 rows instead of fixing it, and round 1 asked for even rows → code
- `review-loop` Round 1 found a short popup cutting the insight mid-sentence and losing `too short for the chart`; the tree's priority had been tested, the section's own cut had not → code
- `design` Round 1 found the branch percentages of one bar can pass 100%, since each is a share of what was queued in that bar → known limit
- `review-loop` Round 1's fit rule let the section take the last rows of a chart that fit without it; round 2 made it leave the chart its minimum, the issue's priority read literally → code
- `tooling` `scripts/screenshots.sh` rewrote ten images whose views this change does not draw; only `docs/queue-health.png` was kept → none
