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

## Design

`chart` builds its tail as: blank line, scope, the four tree lines, then, when `unchanged` is
above 0, a blank line, the heading and the wrapped insight. The chart takes what is left, as
before, so it shrinks first and the bottom of the tail is cut only when no chart row is left.

### Drawn text

| Case | What shows |
| --- | --- |
| `queued` 0 | each branch's percentage is `–` |
| Popup narrower than a tree line | the line is cut with `…` |
| Popup narrower than the insight | the insight wraps, each line under the two-space indent |
| CJK text | none drawn: every label is fixed ASCII and box-drawing text |

## Tasks

1. The tree replaces the flowing totals (tests in `tests/health/open.rs`), percentages and `–`
   for `queued` 0; `Totals::percent` replaces `rate`.
2. The `Insights` section, plain and nerd lightbulb, absent with nothing merged unchanged,
   wrapped when narrow; the chart's priority kept.
3. Docs: the health bullet of `src/ui/AGENTS.md`, `docs/queue-health.png`, the fragment.

## Outcome

## Hurdles
