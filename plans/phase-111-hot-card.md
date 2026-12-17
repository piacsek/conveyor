# Phase 111: a Deployed card warns when an environment runs hot on CPU or memory

## Context

Issue #283, written by the owner: noticing that an environment runs hot on CPU or memory means
opening its details pane (phase 110) or its chart. A Deployed card's title row now warns, between
the name and the marker, when the environment's current ReplicaSet uses 85% or more of its CPU or
memory limit.

## Verified facts (2026-12-17, at `94fe7f1`)

- The orchestrator ran the query read-only against real New Relic through the same
  `newrelic nerdgraph query` the chart sends:
  `SELECT average(cpuCoresUtilization), average(memoryWorkingSetUtilization) FROM
  K8sContainerSample WHERE clusterName = '…' AND namespaceName = '…' AND containerName = '…'
  FACET deploymentName, replicasetName LIMIT MAX SINCE 3 minutes ago`. Each row carries
  `facet` = `[<deployment>, <replicaset>]`, `average.cpuCoresUtilization` and
  `average.memoryWorkingSetUtilization`.
- Every pod of a ReplicaSet has the same limits, so the average of its pods' utilisation is the
  ReplicaSet's use of its total limit.
- `model::usage` (phase 110) holds the whole-percent rounding (half away from zero, a negative
  value reads 0, `null` reads none); `model::memory` holds `quoted` and the NerdGraph results
  reading. `ui::usage` holds the bands: under 70 green, under 85 yellow, under 95
  `Color::Indexed(208)`, else red, and the icons U+F0E7 and U+F035B.
- A Deployed row's pods come from the same fetch as the row (`Deployment::pods`); each pod has the
  sha of its image (`Pod::sha`), and the row the sha of the Deployment's image (`Deployment::sha`).
- Each Deployed tab has its own fetcher; a result lands as `Input::Data(Stage::Deployed, tab, …)`.
- `deployed_row` builds the title row through `card()`, whose right-hand figure is one dim
  string; the marker shrinks by dropping its gap, then its age (#176).
- Zen (`card::quiet`) keeps every card's title row.
- The chart popup's resource line reads `Memory  CPU` under both icon sets.

## Decided

1. Everything the issue asks. The title row shows, between the name and the marker, each
   resource at 85% or more: `<icon> 97%` under nerd icons (U+F0E7 CPU, U+F035B memory), `CPU 97%`
   or `Mem 88%` under plain, CPU first; each segment in its band's colour (orange from 85 to
   under 95, red from 95). Under 85 or with no reading, the card is as today. The card keeps its
   height. On a narrow card the marker drops its gap, then its age, then the warning keeps only
   its higher resource, then drops; the name and `↓N` are never cut. Zen keeps the title row, so
   the warning shows there. The chart popup's resource line reads `󰍛 Memory  CPU` with
   U+F0E7 before `CPU` under nerd icons, unchanged under plain.
2. The value is the current ReplicaSet's average, from the query above, its values quoted with
   `quoted`, rounded as phase 110 rounds them; the threshold compares the rounded number shown.
3. The current ReplicaSet is the one the pods of the row's deployed version (`Pod::sha` equal to
   `Deployment::sha`) belong to: the pod's ReplicaSet owner (`Pod::owner`, from
   `metadata.ownerReferences`). Review round 1 replaced the pod name less its last `-` part,
   since Kubernetes cuts a generated pod name's base to 58 characters, so a long Deployment name
   gave a prefix no facet matched. With none (no pods read yet, none of that version, or no
   ReplicaSet owner; only owned pods are picked from, so a newer bare pod hides nothing), or no facet of that name in the answer, no warning shows.
4. The read runs once per environment with `newrelic_cluster` (and the chart's other conditions:
   a `[newrelic] account_id` and a namespace), when a successful fetch of that Deployed tab
   lands, for that tab's rows only, and lands in that tab. A failed fetch asks nothing. An
   environment whose read is still in flight is not asked again, so a slow New Relic never
   queues reads. A failure clears the reading: no warning, nothing on the card.
5. Smallest options for what the issue leaves open:
   - The segments are two spaces apart (the separator of phase 110's usage), and the warning
     ends three spaces before the marker, as the issue's mock-ups draw it; with no marker
     nothing follows the warning.
   - "Higher resource": the higher rounded value; a tie keeps CPU.
   - While a Deployment rolls out, its marker `rolling out U/D` shrinks to `U/D` first, then the
     warning keeps its higher resource, then drops, then `U/D` drops, as today.
   - Two ReplicaSets of the deployed version (a `rollout restart`): the one of the newest pod
     (latest `started_at`).
   - The reading is kept per tab and row (`env` and target) until the next answer for it; a
     fetch that lands meanwhile keeps the last reading on the card.
   - The reads run on their own `hot` worker thread, so a chart or pod usage read in flight
     never delays them.
   - The demo answers `api` `staging` (current ReplicaSet `api-7d9c6b5f48`, CPU 97 red) and adds
     two pods to `api` `prod` (CPU 52, memory 88, orange); the old staging ReplicaSet answers
     cool values, so only the current one counts. `docs/details.png` and `docs/plain.png` show
     both cards; the chart images (`memory`, `cpu`, `pods`) show the icons; every other image that
     draws the `api` Deployed tab is rerendered too, and `docs/demo.gif` is recorded again.
   - No key, help line or README change.

## States (a Deployed card's title row)

| State | Title row |
| --- | --- |
| no `newrelic_cluster` (or no account, no namespace) | as today, nothing asked |
| no reading yet (asked, before the answer) | as today |
| pods not read, or none of the deployed version | as today |
| the pod of the deployed version has no ReplicaSet owner | as today |
| a newer ownerless pod of the deployed version beside an owned one (`kubectl debug --copy-to`) | the owned pod's ReplicaSet |
| the answer has no facet for the current ReplicaSet | as today |
| both under 85 (84.4 rounds to 84) | as today |
| CPU only at 85 or more (84.5 rounds to 85) | `CPU 85%` orange before the marker |
| memory only at 85 or more | `Mem 88%` orange before the marker |
| both | `CPU 97%  Mem 88%`, each in its band |
| 85 to under 95 | orange (`Indexed(208)`) |
| 95 and up | red |
| CPU over 100 (133.6) | `CPU 134%`, red |
| rolling out, two ReplicaSets answered | the deployed version's ReplicaSet only |
| failure (not found, timeout, NerdGraph error, unreadable) | as today, no error |
| a later fetch lands | the last reading until the new answer |
| another tab's fetch lands | asks for that tab's rows only |
| a failed fetch of the tab lands | nothing asked, the tab's warnings cleared and an answer still in flight for it dropped, until the next successful fetch and answer (review round 2: a dropped Teleport or VPN otherwise kept a stale warning for hours) |
| another tab's fetch fails | this tab's warnings stay |
| zen | the title row with its warning |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `newrelic` on `PATH` | no warning | found again on the next fetch | the user's own binary |
| the CLI's profile (API key, region) | no warning | the next read uses the new profile | shared with every `newrelic` the user runs |
| `[newrelic] account_id` | no warning, nothing asked | the config is read at start only | read only |
| `K8sContainerSample` for the cluster, namespace and container | no warning | each read is a fresh 3 minutes | read only |
| the pods kubectl lists (already read by the fetch) | no warning | the next fetch | read only |

The run is the chart's `newrelic nerdgraph query`: it inherits the environment
(`NEW_RELIC_API_KEY`, `NEW_RELIC_REGION`) and the default profile, passes no `--profile`, and
changes nothing outside conveyor (a `query` operation only reads).

## Widths

The room is the card width less the indent, the health icons, the name and one space.

| Card | Title row |
| --- | --- |
| wide enough | `✓ prod  CPU 97%  Mem 88%   ↓3 ↓1 staging · 2d` |
| no room for the gap | `✓ prod  CPU 97%  Mem 88%   ↓3 · 2d` |
| no room for the age | `✓ prod  CPU 97%  Mem 88%   ↓3` |
| no room for both resources | `✓ prod  CPU 97%   ↓3` (the higher) |
| no room for one | `✓ prod  ↓3` |
| narrowest (the name and `↓N` alone overflow) | `✓ prod ↓3`, the name cut by `card()` as today |
| a CJK name `本番` | measured in cells (`display_width`), so the warning drops two cells sooner |

## Outcome

- A Deployed card's title row warns, between the name and the marker, when the current
  ReplicaSet of an environment uses 85% or more of its CPU or memory limit: `CPU 97%` and
  `Mem 88%` (icons under `nerd`), orange from 85 and red from 95. The marker shrinks first, then
  the warning keeps its higher resource, then drops; zen keeps it.
- One `average(…)` query per environment with `newrelic_cluster`, sent when a successful fetch
  of its tab lands, on its own `hot` worker, never twice in flight.
- Review round 1 matched the ReplicaSet through the pods' `ownerReferences` instead of their
  names, which Kubernetes cuts for long Deployment names. Round 2 cleared a tab's warnings on a
  failed fetch, dropped an answer in flight for it, and picked only owned pods.
- The chart popup's resource line carries the CPU and memory icons under `nerd`.
- The demo runs staging hot on CPU and prod hot on memory; every image of the `api` Deployed
  tab and `docs/demo.gif` were rerendered.
- Left for later by the owner's limit of 3 review rounds: #291 (a read sent before an outage can
  land after the recovery and win) and #292 (a sidecar first container hides the pod's sha, so
  no warning shows).
- Skipped: nothing the issue asked for.

## Hurdles

- `review-loop` the ReplicaSet lookup took a round: the pod name less its last part misses when Kubernetes cuts a long name → code
- `review-loop` the reading's lifetime took a round: a failed fetch kept a stale warning for hours → code
- `review-loop` round 3 found two more should findings past the owner's limit of 3 rounds, logged as #291 and #292 → backlog
