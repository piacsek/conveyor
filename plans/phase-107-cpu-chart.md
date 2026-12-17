# Phase 107: the chart popup shows CPU as well as memory

## Context

Issue #277, written by the owner: `S` then `g` on a Deployed row charts memory only, so CPU
means leaving conveyor for New Relic. The chart popup of phases 105 and 106 gains a second
resource, CPU, and a line at its top naming both.

## Verified facts (2026-12-17, at `3d38136`)

- The orchestrator ran the CPU query read-only through `newrelic nerdgraph query`, with the same
  GraphQL string and `--variables` the memory chart sends:
  `SELECT max(cpuCoresUtilization) FROM K8sContainerSample WHERE clusterName = '…' AND
  namespaceName = '…' AND containerName = '…' FACET podName LIMIT MAX SINCE 1 hour ago
  TIMESERIES 1 minute`. The rows have the memory rows' shape, with the key
  `max.cpuCoresUtilization`:

  ```json
  {"beginTimeSeconds":1797467882,"endTimeSeconds":1797467942,"facet":"<pod>","max.cpuCoresUtilization":null,"podName":"<pod>"}
  ```

- The values are percentages of the container's CPU limit (one environment peaked at 91.07 in
  the hour) and go past 100 when a pod bursts; `null` marks a minute a pod did not exist, which
  the parser already skips.
- The y axis of phase 105 is already scaled to the data (the highest sample rounded up to 10 %),
  with no cap at 100 %, so it holds a CPU burst as it is.
- `[[repo.deploy]] system` reaches every `Deployment` as `system` (`sources::fetch`); it may be
  blank when the config has a single deploy (`config::values::check_systems`).

## Decided

1. Everything the issue asks: a line at the top of the popup, `Memory  CPU`, the shown one bold
   and reversed like the tab bar's active tab, the other dim; `h` and `l` show the previous and
   next resource and neither wraps; CPU is `max(cpuCoresUtilization)` from `K8sContainerSample`
   FACET `podName` with the memory query's filters, window and refresh; its y axis scales to the
   data, past 100 %; the popup opens on memory; the help view and the popup's hint list `h`/`l`.
2. The owner's tweak: the popup title names the application, ` <system> · <env> ` (` acme · prod `),
   since the resource is named on the new line; a blank `system` leaves ` <env> `.
3. One `Resource` enum in `src/model/memory.rs` (`Memory`, `Cpu`, in `Resource::ALL`'s order)
   names the NRQL aggregate, the key the parser reads, the name on the line and the word of the
   loading line. Memory and CPU are the only resources: nothing is built for a third.
4. The resource travels on `MemoryAsk` and lives on `MemoryView`; the target is unchanged but for
   the new `system`. The `memory` names of phase 105 (`MemoryView`, `Mode::Memory`, the worker)
   stay: renaming them is churn with no effect a user sees.
5. Smallest options for what the issue leaves open:
   - Switching drops the chart on screen and reads the new resource at once (`reading CPU from New
     Relic…`), with a new serial, so an answer still on its way for the old resource is dropped;
     nothing is cached per resource. The 30 s re-read counts from that answer.
   - The resource line takes the popup's first inner line, above the body; at a width narrower
     than the line it is cut by the popup's edge, like any `Paragraph`.
   - The two names are joined by two spaces, as the issue writes them, not by the tab bar's ` │ `.
   - The hint reads `h/l resource · r re-read · Esc close`, cut with `…` like today.
   - The help view gains one `VIEW` row after `H`: `h l` · `chart resource`; the README key table
     mirrors it.
   - `S` still offers `g  memory`: the popup opens on memory.
   - The loading and empty lines name the resource shown: `reading CPU from New Relic…`; the empty
     line is unchanged (it names the container and namespace, not the resource).
6. The demo answers a CPU query with invented percentages, one pod bursting past 100 %, and a
   new `shoot cpu` renders the popup on CPU.

## States (the chart popup)

| State | Resource line | Body | Hint |
| --- | --- | --- | --- |
| opened from `S` `g` | `Memory` highlighted | `reading memory from New Relic…` | `h/l resource · r re-read · Esc close` |
| `l` on memory | `CPU` highlighted | `reading CPU from New Relic…`, a new ask | same |
| `l` on CPU (the last) | unchanged | unchanged, no ask | same |
| `h` on CPU | `Memory` highlighted | `reading memory from New Relic…`, a new ask | same |
| `h` on memory (the first) | unchanged | unchanged, no ask | same |
| switch while an ask is in flight | the new one | reading line; the old answer is dropped when it lands | same |
| CPU answered, highest 91.07 % | `CPU` | chart, y axis to 100 % | same |
| CPU answered, a burst to 213.4 % | `CPU` | chart, y axis to 220 % | same |
| CPU answered, every minute `null` | `CPU` | `no samples in the last hour for container <deployment> in <namespace>` | same |
| any failure | the shown one | red, as in phases 105 and 106 | same |
| `system` blank | unchanged | unchanged | title ` <env> ` |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `newrelic` on `PATH` | `newrelic not found on PATH` in the popup | found again on the next read | the user's own binary |
| the CLI's profile (API key, region) | the CLI's error, in red | the next read (30 s, `r`, `h`/`l`) uses the new profile | shared with every `newrelic` the user runs |
| `cpuCoresUtilization` of `K8sContainerSample` for the cluster, namespace and container | `no samples in the last hour for container … in …` | each read is a fresh hour | read only |

The CPU read runs the same `newrelic nerdgraph query` as memory: it inherits the environment
and the default profile, passes no `--profile`, and changes nothing outside conveyor.

## Widths

The popup is at most 80 × 24 as before; the resource line takes one row from the body.

| Popup inner width | Title | Resource line | Hint |
| --- | --- | --- | --- |
| 76 (a body 80 wide or more) | ` acme · prod ` | `Memory  CPU` whole | whole |
| 24 (a body 28 wide, the narrowest chart) | ` acme · prod ` | `Memory  CPU` whole (11 cells) | `h/l resource · r re-rea…` |
| a CJK system `生産` | ` 生産 · prod `, cut with `…` by `truncate` at the popup's width | unchanged | unchanged |
| under 11 | cut | cut by the popup's edge | cut with `…` |

## Outcome

- `S` then `g` on a Deployed row opens the chart popup on memory; a `Memory  CPU` line at its top
  shows which resource is charted, and `h`/`l` switch without wrapping. CPU is
  `max(cpuCoresUtilization)` per pod, with the memory query's filters, window and refresh, and
  its y axis passes 100 % on a burst.
- The popup title names the application and the environment (` <system> · <env> `).
- The help view and the README key table gain `h l` · `chart resource`; `docs/cpu.png` added,
  `docs/memory.png` and `docs/help.png` rerendered.
- The CPU query is the one the orchestrator ran read-only against New Relic before the build.
- Review round 1 was clean.
- Skipped: nothing the issue asked for.

## Hurdles

- `process` the scope changed mid-build (no resource beyond memory and CPU), so the resource stepping became two plain matches → code
- `tooling` `scripts/screenshots.sh` without `--only` rewrote 11 images whose views had not changed, reverted by hand → none
