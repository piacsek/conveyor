# Phase 105: a memory chart for a Deployed environment

## Context

The owner's request, approved with `gaswtr`: the first iteration of bringing a usage chart into
conveyor. The owner's current tool is a bash script that runs the `newrelic` CLI and pipes it to
a Python chart. The Deployed `S` popup (`Manage <env>`) gains `g  memory`, which opens a centred
popup holding one chart: the % of the memory limit each pod of the environment used over the
last hour, read from New Relic. No Python and no new crate: ratatui's own `Chart` widget draws
it with braille markers, as the merge queue health popup (`H`) is drawn by conveyor itself.

## Verified facts (2026-12-16, at `6744876`)

- `newrelic nrql query --help` (the CLI on the owner's machine): `--accountId int` and
  `--query string`, output `--format` JSON by default. Not run against any account.
- The CLI prints NerdGraph's `nrql.results` as a JSON array; the owner's script reads it with
  `jq '.[] | … .beginTimeSeconds …'` and `.[0]["uniques.podName"]`, so an aggregate is keyed
  `<function>.<attribute>`.
- NerdGraph flattens a `FACET … TIMESERIES` result into one row per facet and bucket (New
  Relic's nr1-workshop, lab 4): `beginTimeSeconds`, `endTimeSeconds`, `facet` (the facet
  value), the facet attribute again under its own name, and the aggregate. The shape parsed:

  ```json
  [
    {
      "beginTimeSeconds": 1800000000,
      "endTimeSeconds": 1800000060,
      "facet": "api-7c9d8b6f5-x2k4q",
      "podName": "api-7c9d8b6f5-x2k4q",
      "max.memoryWorkingSetUtilization": 41.7
    }
  ]
  ```

  A bucket without a sample carries `null` for the aggregate.
- NRQL string literals are single-quoted; a quote inside one is written `\'`, a backslash `\\`.
- `src/sources/argocd.rs` is the precedent for a new CLI: `runner::run` (the spawn lock, its
  own process group, a deadline), a null stdin, `Log::call`, `not found on PATH` for a missing
  program.
- The `S` popup's letters avoid Normal-mode keys unless the action writes nothing to GitHub
  (`c`, `k`, `l`); `g` (`gg`, first row) is one, and the chart writes nothing.
- `scripts/screenshots.sh` shoots the health popup (`queue-health`) and the Deployed popup
  (`k9s`, `sync`); `docs/details.png` shows no popup.

## Decided

1. Config: `[newrelic] account_id = <int>` (a table of its own, `deny_unknown_fields`) and an
   optional `newrelic_cluster` on `[[repo.deploy.env]]`. Both print in `conveyor config` when
   set, neither when unset. A blank `newrelic_cluster`, or one with spaces around it, is
   refused at load like `argocd_app`, since the query would match nothing.
2. The query is the owner's, one call per read:
   `SELECT max(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = '<cluster>'
   AND namespaceName = '<namespace>' AND containerName = '<deployment>' FACET podName LIMIT MAX
   SINCE 1 hour ago TIMESERIES 1 minute`. Each value is escaped (`\` then `'`), not refused:
   Kubernetes names cannot hold a quote, and the cluster is the user's own text. The clause on
   `namespaceName` is always sent: without it two environments on one cluster would chart each
   other's pods. `LIMIT MAX` because NRQL keeps only the top 10 facets.
3. `g  memory` is offered on every Deployed row; dim with `no [newrelic] account_id` first, else
   `no newrelic_cluster for <env>`, else `no namespace for <env>` (an environment that leaves
   `namespace` to its context; conveyor does not resolve kubectl's default). It acts on the letter: it writes nothing.
4. The popup is `Mode::Memory(MemoryView)`, holding the target, the serial of its last ask and
   what it read. Every ask takes the next serial; a result lands only while the popup shows that
   serial, so one that arrives after `Esc`, or for another environment, is dropped. `r` asks
   again unless an ask is in flight; a tick 30 s after the last answer or failure landed asks
   again while the popup is open (nothing is due while an ask is in flight, so a slow New Relic
   is never asked back to back) (`App::memory_due`, from `run()`'s tick, the simplest seam: the refresh fetchers
   are per stage and tab). The last chart stays on screen while a re-read runs. Each ask also
   writes its serial to `App::memory_latest` (`None` once the popup closes), shared with the
   worker like `health_latest`, and `worker::read_memory` skips a queued ask that is no longer
   the latest before it spawns `newrelic`. A call already running for a closed popup still
   holds the worker until it ends, up to 30 s (`docs/known-limits.md`).
5. Values are kept as hundredths of a percent (`u32`), so `Input` and `Mode` keep `Eq`.
6. The legend is drawn by conveyor under the chart, not ratatui's, which hides itself past a
   quarter of the chart: one entry per pod, packed on lines, each name cut from the left
   (`…x2k4q`) when wider than the popup, since pods of one deployment differ only at the end.
   The legend takes at most the rows the chart's 5 leave; pods past them fold into a dim
   `+N more` at the end of its last line, which drops pods from that line until the count fits.
7. One `memory` worker; `newrelic` gets a 30 s deadline (`did not answer within 30s`). A failed
   call shows its first `FATA[`/`level=fatal` line without the logrus prefix (a piped
   `level=fatal` line: its `msg` value, unquoted), else its last line, else `newrelic exited with <code>`.
8. The demo answers invented pods for every environment, so the demo and the screenshot draw a
   chart; a new `shoot memory` renders the popup, and the Deployed popup's images are shot again.
   `scripts/svg-cells.py` fits each run of braille to its cells, since FiraCode has none and the
   fallback's wider advance pushed every chart row's border to the right.

## States (the memory popup)

| State | Popup body | Hint |
| --- | --- | --- |
| first read in flight | `reading memory from New Relic…` | `r re-read · Esc close` |
| read, samples | the chart, its legend, dim `read at HH:MM:SS` | same |
| read, no samples | `no samples in the last hour for container <deployment> in <namespace>`, wrapped | same |
| re-read in flight | the last chart or message, unchanged | same |
| `newrelic` missing | red `newrelic not found on PATH` | same |
| logged out or refused | red, the CLI's own line | same |
| no answer within 30 s | red `newrelic did not answer within 30s` | same |
| unparseable answer | red `could not read New Relic's answer: <why>` | same |
| result after `Esc` or for another env | dropped | none |
| popup too narrow or short | `too narrow for the chart` / `too short for the chart` | same |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `newrelic` on `PATH` | `newrelic not found on PATH` in the popup | found again on the next read | the user's own binary |
| the CLI's profile (API key, region) | the CLI's error, in red | the next read (30 s or `r`) uses the new profile | shared with every `newrelic` the user runs |
| `K8sContainerSample` for the cluster, namespace and container | `no samples in the last hour for container … in …` | each read is a fresh hour | read only |

## Widths

The popup is at most 80 × 24, centred over the body like the health popup. The narrowest body that draws a
chart needs room for the y labels (`100%`), the x labels and one column of braille; below that
the popup reads `too narrow for the chart`. A long pod name is cut from the left with `…` to
the popup's inner width; the title (`memory · <env>`) is cut as the health title is. A CJK
environment name only changes the title. The empty line wraps whole at every width: at the
narrowest it takes three lines (`no samples in the last` / `hour for container api` / `in web`).

| Popup inner width | Legend line | Chart |
| --- | --- | --- |
| 76 (a body 80 wide or more) | three `━ api-7c9d8b6f5-x2k4q` entries, then `+N more` on the last | drawn |
| 24 (a body 28 wide, the narrowest) | one entry, the last line `+N more` alone | drawn, 5 rows |
| under 24 | none | `too narrow for the chart` |

## Outcome

### Sweep

Phases 100 to 104. Read: the report of `scripts/sweep-report.sh 100` (16 hurdles: design 10,
review-loop 2, test-seam 2, ci 1, tooling 1; 3 `→ none`), every Outcome and Hurdles of phases 100
to 104, the phase 95 sweep and `plans/metrics.md`. The owner chose on 2026-12-16.

- Review rounds found what an outside program needs and changes one at a time: 103 took five
  rounds over how `tsh` runs (its path, flags, env) and what it changes (kubectl's context, the
  tsh profile, browser logins), and 100 took five over paging states. #243 declined the
  state-table side of this; the program side is new → rule in `docs/process.md` (the
  outside-reads table lists what a program must inherit and what it changes).
- A test failed on its data or width instead of the code, `→ none` twice (100: a filter typed
  `b` matching every row; 104: a CJK test at a width that draws the column bar) → rule in
  `tests/AGENTS.md` (a red run counts only when it fails for the reason the test names).
- Widths broke three times in two phases despite the widths table (102 round 1; 104 rounds 1 and
  2) → backlog: one test that draws each view at every width from the narrowest up.
- The macOS flake job cancelled without a step (103) → declined: once, and the next push passed.
- Metrics: rounds 5, 1, 3, 5, 3; reviewer tokens per round from 86,895 to 175,256, with no trend
  over five rows. The two five-round phases are the two that run or page outside state. The
  orchestrator's context is recorded from 102; 100 and 101 read `unknown`. 104's Ready, Merged
  and Released were backfilled from GitHub.

- `S` then `g` on a Deployed row opens a centred popup charting each pod's memory as % of its
  limit over the last hour, one braille line per pod, read with one `newrelic nrql query`
  (`FACET podName LIMIT MAX TIMESERIES 1 minute`) and drawn with ratatui's `Chart`; no Python and
  no new crate. It re-reads 30 s after each answer, `r` re-reads, `Esc`/`q` close.
- Config: `[newrelic] account_id` and `newrelic_cluster` per `[[deploy.env]]`; `g` is dim
  without either, or without a `namespace`. Values are escaped into the NRQL.
- The legend folds pods past its room into `+N more`; the empty line names the container and
  namespace searched; a failed CLI shows its fatal message only; `g` stays offered while a
  write runs on the row; queued stale asks are skipped.
- Declined as known limits: the container name is the deployment's, and a call already running
  for a closed popup holds the worker until it ends (round 4).
- `scripts/svg-cells.py` sizes braille runs to their cells, since the screenshot font has no
  braille. `docs/memory.png` added.
- Skipped: nothing the request asked for.

## Hurdles

- `design` dropping the namespace clause for an env without one (round 1) let two envs on one cluster chart each other's pods (round 3); `g` is dim without a namespace instead → code
- `api-shape` NRQL returns 10 facets unless asked for more, and the CLI's piped logrus lines are `key=value`, not `FATA[` (rounds 1 and 2) → code
- `design` the memory reads queued behind dropped asks and re-read nonstop on a slow New Relic (rounds 3 and 4) → code
- `design` a call already running for a closed popup still holds the worker (round 4) → known limit
- `tooling` braille drew wider than its cell in the screenshot font, pushing the chart's border → code
