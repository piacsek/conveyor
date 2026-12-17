# Phase 110: the details pane shows each pod's current CPU and memory use

## Context

Issue #282, written by the owner: seeing how much CPU and memory each pod of a Deployed
environment uses right now means opening the chart popup (`S` `g`). Each pod row of the Deployed
details pane gains its current CPU and memory use, read from New Relic with one call per
environment.

Phase 110 is a multiple of 5, but the owner asked to skip the sweep this session (2026-12-16):
phases 106 to 109 carry to the next sweep, which passes 106 as its first phase to
`scripts/sweep-report.sh`.

## Verified facts (2026-12-17, at `44223be`)

- The orchestrator ran the query read-only against real New Relic through the same
  `newrelic nerdgraph query` the chart sends:
  `SELECT latest(cpuCoresUtilization), latest(memoryWorkingSetUtilization) FROM K8sContainerSample
  WHERE clusterName = '…' AND namespaceName = '…' AND containerName = '…' FACET podName LIMIT MAX
  SINCE 3 minutes ago`. Each row carries `facet`, `podName`, `latest.cpuCoresUtilization` and
  `latest.memoryWorkingSetUtilization`; `latest()` skips nulls.
- The 3-minute window matches phase 108's `RUNNING_WITHIN_SECS` (180 s), so a late scrape does not
  blank a live pod.
- `model::memory` holds `quoted` (NRQL value escaping), the NerdGraph `errors` and
  `actor.account.nrql.results` reading, and the facet name reading; the chart's parser uses them.
- The details pane draws one line per pod (`ui::details::pod_lines`): glyph, name, status,
  `restarts N`, age, sha, joined by two spaces, in a `Paragraph` without wrap, so a line wider than
  the pane is clipped at its right edge.
- The details pane has no timer of its own: its pod rows change when a Deployed fetch lands
  (`Input::Data(Stage::Deployed, …)`, every `[[repo.deploy]] refresh_secs`, 120 s by default, or `r`).
- The demo lists pods for `api` `staging` only (`acme-staging`, three pods).

## Decided

1. Everything the issue asks: each pod row of the Deployed details pane ends with
   `CPU N%  Mem N%`; under `[ui] icons = "nerd"` each label follows its icon, U+F0E7 (`nf-fa-bolt`)
   for CPU and U+F035B (`nf-md-memory`) for Mem; under `plain` no icon. Each segment (icon, label,
   value) is coloured by its value: under 70 green, 70 to under 85 yellow, 85 to under 95 orange,
   95 and up red. `CPU –` and `Mem –`, dim, before New Relic answers, for a pod with no sample in
   the window, and for an environment without `newrelic_cluster`. One New Relic call per
   environment, never one per pod.
2. The query is the one above, its values quoted with `quoted`.
3. Values round to whole percents (half away from zero); the band is picked on the rounded value,
   so the colour always matches the number read. CPU above 100 shows as is (`CPU 134%`, red).
4. Orange is `Color::Indexed(208)`, the 256-colour palette's orange: the ANSI palette has none and
   hex is not allowed; `src/ui/AGENTS.md` records it as the one indexed colour.
5. The reading lives with the details pane (`App::usage`, a `UsageView`): it is asked when the pane
   shows a Deployed row with `newrelic_cluster`, a `[newrelic] account_id` and a namespace (the
   chart's own conditions), and asked again each time a successful fetch of the Deployed tab on
   screen lands while it shows that row and no ask is in flight (review round 1: a background
   tab's fetch, each tab having its own fetcher, or a failed one re-read the row for nothing); the last answer stays on screen meanwhile. Each ask takes a serial;
   an answer for another serial (another row, tab, focus, or a closed pane) is dropped, and
   `App::usage_latest` lets the `usage` worker skip a queued ask that is no longer the latest, as
   the chart's does. A failure shows the dim `–` values and puts no error on the pane.
6. On a narrow pane the usage segments are cut after the existing fields: they come last on the
   line, and the pane clips at its right edge, as it does today.
7. Smallest options for what the issue leaves open:
   - The usage follows the row's last field after two spaces, the separator of the row's fields,
     and the two segments are two spaces apart: `…  8c1f2a7d  CPU 12%  Mem 14%`. Under `nerd` a
     segment reads `<icon> CPU 12%`.
   - A dim `–` segment keeps its icon, dim too.
   - Every pod row gets the segments, a finished or terminating one included (it usually reads
     `–`, having no recent sample).
   - Leaving the row (another row, tab or column, or closing the pane) drops the reading; coming
     back asks again (nothing is cached per row).
   - A negative value (not seen) clamps to 0.
   - The usage runs on its own `usage` worker thread, so a chart read in flight never delays it.
   - The demo answers its three staging pods 12/41, 78/88 and 134/97 (CPU/Mem), so four bands show;
     a new `shoot usage` renders the Deployed details pane on staging under nerd icons
     (`docs/usage.png`). `docs/details.png` and `docs/plain.png` show My PRs' details, which this
     does not change; they are rerendered to check.
   - No key, help line or README change.

## States (one pod row's usage)

| State | Shows |
| --- | --- |
| no `newrelic_cluster` (or no account, no namespace) | `CPU –  Mem –` dim, nothing asked |
| asked, before the answer | `CPU –  Mem –` dim |
| answered, the pod in it with both values | `CPU N%  Mem N%`, each in its band's colour |
| answered, the pod missing from it | `CPU –  Mem –` dim |
| answered, the pod in it with one value null | that segment `–` dim, the other coloured |
| failure (any: not found, timeout, NerdGraph error, unreadable) | `CPU –  Mem –` dim, no error line |
| re-asked when the shown Deployed tab's fetch lands | the last answer until the new one lands |
| another Deployed tab's fetch, or a failed one, lands | nothing asked |
| answer for a row no longer shown | dropped |
| N under 70 (e.g. 12) | green |
| 70 to under 85 (69.5 rounds to 70) | yellow |
| 85 to under 95 | orange (`Indexed(208)`) |
| 95 and up | red |
| CPU over 100 (133.6) | `CPU 134%`, red |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `newrelic` on `PATH` | dim `–` | found again on the next Deployed refresh | the user's own binary |
| the CLI's profile (API key, region) | dim `–` | the next ask uses the new profile | shared with every `newrelic` the user runs |
| `[newrelic] account_id` | dim `–`, nothing asked | the config is read at start only | read only |
| `K8sContainerSample` for the cluster, namespace and container | dim `–` | each ask reads a fresh 3 minutes | read only |

The run is the chart's `newrelic nerdgraph query`: it inherits the environment
(`NEW_RELIC_API_KEY`, `NEW_RELIC_REGION`) and the default profile, passes no `--profile`, and
changes nothing outside conveyor (a `query` operation only reads).

## Widths

| Details pane inner width | Pod row |
| --- | --- |
| 156 (a 160-column terminal) | whole: the demo's widest row, `✗ api-7d9c6b5f48-x2k9p  CrashLoopBackOff  restarts 7  8m  b7e4d2c9  CPU 134%  Mem 97%`, is 79 cells (83 with icons) |
| 58 (a 60-column terminal) | the fields whole, the usage clipped at the edge (`…  restarts 0  CPU 12%  Mem `) |
| 30 | the name and status, the rest clipped at the edge |
| a CJK environment name | not on the row: pod names are ASCII |

## Outcome

### Sweep

Skipped at the owner's request on 2026-12-16. Phases 106 to 109 carry to the next sweep, which passes 106 as its first phase to `scripts/sweep-report.sh`.

### Phase

- Each pod row of a Deployed environment's details pane ends with `CPU N%  Mem N%` (icons under
  `nerd`), each segment coloured by its band (green, yellow, `Indexed(208)` orange, red), dim `–`
  before the answer, for a pod without a value, after a failure and where the chart could not
  read. One `latest(…)` query per environment on its own `usage` worker.
- The pane asks when it shows a Deployed row, and again when a successful fetch of the shown
  Deployed tab lands (review round 1 scoped it: every tab's fetch, failed ones included, re-read
  the row). Review round 2 was clean.
- The demo answers its staging pods across four bands; `docs/usage.png` added, `docs/details.png`
  and `docs/plain.png` unchanged.
- Skipped: nothing the issue asked for.

## Hurdles

- `review-loop` the re-read fired on every Deployed tab's fetch, failed ones included, so four deploy tabs read the shown row four times per interval → code
- `process` the sweep due at phase 110 was skipped by the owner, but `tests/plans.rs` needs `### Sweep` from the first ship, so its note went in before the rest of the outcome → none
