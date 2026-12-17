# src/model

How the answers from `gh` and `kubectl` are parsed and judged. Rules and working agreements are in the root `AGENTS.md`.

## Data sources (verified 2026-09-10, all through `gh`)

- **My PRs, the checks** (the query and its paging are in `src/sources/AGENTS.md`):
  **One line per check.** `contexts` lists a check run for every workflow run on the head commit,
  and a workflow can run more than once on the same commit (another `pull_request` event, a
  re-run), so the same job came back two or four times. `newest_checks` keeps the highest
  `databaseId` per (status or check run, workflow name, event, check name), read from
  `checkSuite { app { slug } workflowRun { event workflow { name } } }`; a check run from an app
  that is not Actions has no workflow run, so its app slug stands in for the workflow (two apps
  posting `test` both stay, labelled `<app> / test`). Checks that survive with the same
  name are labelled `<workflow> / <name>`, and `<workflow> / <name> (<event>)` when one workflow
  ran for two events (`on: [push, pull_request]`), so they never look like duplicates.
  `StatusContext`s are already one per context and never collapse into a check run.
  **A cancelled run is dropped once a newer run of its workflow exists.** Per-name dedup alone
  let a job only the old run had survive: a concurrency group cancelled run A, its
  `if: always()` status job failed, and run B had not created that job yet, so the card read `✗`
  while everything else was pending. `superseded_by_a_newer_run` drops every check whose
  `checkSuite.conclusion` is `CANCELLED` when a higher `workflowRun.databaseId` exists for the
  same workflow and event. A run that finished on its own keeps its checks, so a newer run that
  skips a job (a `labeled` trigger) cannot hide a real result. A newer run with no check run yet
  is invisible here, so the old `✗` stays until its first job appears. "Newer" is the higher run
  id, not the later start: re-running an older run that cancels a newer one leaves the newer
  run's leftovers in place. Ordering by check-run id instead was rejected because a cancelled
  run's status job is created at cancel time, often after the newer run's first jobs.
  **The card's check state follows that list, not GitHub's rollup.** `statusCheckRollup.state`
  counts every run on the commit, so a run a concurrency group cancelled kept a PR at `FAILURE`
  after its replacement passed. `prs::overall` reads the deduplicated checks: any failure, else
  any pending, else any unknown, else success; the rollup only answers when there are no
  contexts. The card can therefore read `✓` while GitHub's page still shows a red cross.
  **A check run `WAITING` awaits an approval** (`Check::awaiting_approval`; it still reads
  pending; `REQUESTED` is a check run about to start, so it reads as running), and every check of a run whose suite has no conclusion and whose
  unfinished check runs all await one carries `Check::run_awaits_approval` (#198), so the watch
  can tell a run held open by an environment approval from one still running.
  **Each check line carries its time.** `CheckRun.startedAt`/`completedAt` feed `Check::took`:
  finished checks show how long they took, running ones the time since they started (redrawn
  on every tick). A check with no `startedAt`, a `StatusContext` (no timing in the schema) and
  a skipped check show none: GitHub stamps skipped checks with both times (equal on about half
  of them, a second or two apart on the rest), which read as a meaningless `0s`. Job and run lines in the details pane use the same
  `text::elapsed` (`3m59s`, `1h04m`); cards keep the coarse `text::duration` (`3m`) because
  seconds pushed the status word off a 40-column card.
- **No merge queue is data, not a failure.** `queue::parse` answers `mergeQueue: null` with
  `Queue { absent: true, .. }`, so a repository without one never reads as a column error.
- **A queue entry carries its whole merge-group run.** `parse_merge_group_runs` builds a
  `Build` per run through `builds::parse_run` (the two endpoints return the same run shape) and
  `attach_runs` hangs it on `QueueEntry::run`, so the queue's details pane shows the run line
  and its jobs exactly as Main builds does, `b` opens it, and the card carries its run number.
  Once an entry has a run, **the run speaks for the entry**: the card's glyph and status word
  come from `Build::status` (`build_glyph`/`status_word`), not from `CheckState`, and the pane
  drops its `checks:` line because the run line carries the same fact. `CheckState` has no word
  for a cancelled run — a merge queue cancels runs routinely when it re-batches — and squeezing
  one in made the card say `✗ failure` while the pane below it said `cancelled`. The GraphQL
  rollup is left untouched on the entry and is what a run-less entry still reads from.
  `App::selected_run` is what the jobs machinery keys on, so jobs are fetched for whichever of
  the two columns is focused, and `age_jobs` sweeps both.
- **A run that parses to `BuildStatus::Unknown` still speaks for the entry**, so the card reads
  `? · ?` even when the GraphQL rollup had an opinion. That is the contract, not an oversight:
  one source per entry beats two that can disagree, and an unrecognised `status`/`conclusion`
  pair from GitHub is a reason to say "I do not know", not to quietly fall back to a rollup
  computed at a different moment.
- **The newest run wins, by `id`.** `attach_runs` takes the `max_by_key(id)` among the runs
  matching an entry's number, never the first match: a queue that re-batches leaves two runs on
  the same `pr-<N>-` branch prefix, and REST order is not a promise. Ids are monotonic in time
  across the whole of GitHub, which `run_number` is not (it is per workflow, and a merge group
  can run more than one).
- **Jobs, the parsing** (the route and the jobs state are in `src/app/AGENTS.md`):
  **One line per job, newest attempt wins.** The jobs route's default `filter=latest` goes by
  `completed_at`, so during a re-run the previous attempt's finished job comes back next to the
  new in-progress one under the same name; `parse_jobs` keeps, per name, the jobs of that name's
  newest `run_attempt` (two jobs sharing a name in one attempt both stay).
  A job's failed step is the first step with a failing conclusion.
  `tests/fixtures/jobs.json` is a real capture of this repo's run 34509123916, trimmed to
  `id name status conclusion started_at completed_at html_url steps[]`.
- **Deploy health comes from a second call.** After the Deployment, `DeploySource` runs
  `kubectl … get pods -l <matchLabels as k=v,k=v> -o json --request-timeout=10s` and
  `deployed::health(&Rollout, Option<&[Pod]>)` judges the row, in this order: `Alert` when
  replicas are wanted and none is available (`0 of 2 available`), whatever the `Available`
  condition says; `Warning` when the `Available` condition is not `True` but something still
  serves (`1 of 2 available`); `Warning` when a pod that is not
  terminating, `Failed` or `Succeeded` has a container (init containers included) waiting in
  `CrashLoopBackOff`, `ImagePullBackOff`, `ErrImagePull`, `CreateContainerConfigError`,
  `CreateContainerError`, `RunContainerError` or `InvalidImageName` (`1 of 3
  pods CrashLoopBackOff`; `2 of 3 pods stuck` when the reasons differ), or a container that is
  not ready, has restarted and has a last exit (`restarting`: a crashlooping container spends
  part of each cycle running, and a refresh landing there used to read healthy), or the pod
  cannot be placed (`PodScheduled` is `False` with `Unschedulable`: it has no container yet, so
  nothing else fires until the progress deadline, about 10 minutes; with a cluster autoscaler
  this can show for a minute or two of a normal rollout while a node boots), or when `Progressing` is `False` with `ProgressDeadlineExceeded`
  (`rollout stalled`), or when `ReplicaFailure` is `True` (`replicas cannot be created`: a quota
  error leaves no pod to show as stuck); `Unread` when the pods were not read; else `Healthy`.
  The pod's waiting reason and `last exit` come from the container that makes it stuck, not
  from the first one that waits. A pod is ready when its `Ready` condition is `True` (a
  readiness gate can hold a pod whose containers are all ready); the containers decide only
  when the condition is absent. The `restarting` word can be stale: `lastState.terminated`
  stays for as long as `restartCount > 0`, so a pod that crashed long ago and is unready now
  for another reason still reads `restarting` with its old exit. Two states still read healthy
  and are accepted: a crashlooping container with no readiness probe is `ready` whenever it
  runs, so a refresh landing there shows no icon; and a Deployment of four or more replicas
  that lost one pod to a failing readiness probe stays `Available` (the default 25% allowance),
  because warning on `available < desired` would flag every normal rollout, which the user
  declined.
  **Red means nothing is serving, not "Kubernetes says not Available".** `Available` is
  `availableReplicas >= replicas - maxUnavailable`, and the default 25% rounds down to 0 for 2
  or 3 replicas, so one pod down flipped it and the card read `1 of 2 available` in red while
  the other pod served; the user chose red for an outage only. It also catches the reverse: with
  `maxUnavailable` at 100% the condition stays `True` with nothing running.
  The health icon sits in the card's icon slot after the version glyph, which means which sha
  is live, or that it is still rolling out (`◐` at main): yellow `⚠`, red `‼`, grey `?`. A card with no icon means the pods were
  read and are fine. **Pods that cannot be read are never silent**: a failed pods call (RBAC, a
  timeout), unparseable output or a selector without `matchLabels` sets `pods_error`, not the
  row's `error`, and the card shows the grey `?` with `pods not read: <error>`; under a louder `‼` or `⚠` the
  icon gives way but the line stays. The user asked
  for that: without it a crashlooping version looked healthy wherever `get pods` was denied.
- **Merge queue health** (`health.rs`, #157): a removal with reason `failed_checks` is a kick,
  `merged` is a stay that ended merged (`LeftMerged`), any other reason, `null` included,
  is "removed otherwise"; a commit or a force-push is a change. `totals(pulls, from, to)` counts
  each add inside `[from, to)` once, by what ended its stay (the next removal, merge, add or
  force-push of its pull request, or a commit unless the next queue event after it is a removal:
  a commit is dated by its committer's clock, not its push, so one made in the queue and pushed
  after a kick sorts before the kick and must not hide it, #218), wherever it falls (#211): merged (`LeftMerged` or a merge), kicked,
  removed otherwise (an add, a push, or no end on a pull request no longer open), or still queued
  (no end yet, the pull request open), so the rows sum to queued. Kicked then merged unchanged
  counts per pull request one such kick with no commit in its stay whose next merge-or-change is
  a merge that went through the queue. Skipped counts each `MergedEvent` inside the span, at or after the first add the
  reading saw on its base (`baseRefName`; a base never queued counts none), whose pull
  request's last add before it ended kicked, removed or pushed before it, or that has no add
  (the states: the #211 entry of `plans/unphased.md`). The chart and `last_kick` file a kick
  under its add's time too (`kicks_at`), and the rate's bars every add under its time (`adds_at`). `Totals::percent(count)`
  is count ÷ queued to a tenth, `None` with nothing queued. `Period::start` is local midnight, Monday,
  the 1st, the same day three months before (clamped to a shorter month's last day, #264), 1 January, or 1 January of the year before
  (`LastYear`, the one `closed` period), by the offset conveyor started with; `Period::end` takes
  that start, not a time inside the period, since last year's start is a year before now; the
  last 3 months end after the last day whose window starts there, so a start clamped to a
  month's last day keeps up to 3 empty days at the end. `step`
  is the finest of 1h, 3h, 6h, 12h, 1d, 2d, 1w, 2w, 4w whose bar count fits the plot, for every
  period: a bar is a fixed length from the period start (a calendar month would make bars of
  different lengths), so a week bar starts on 1 January's weekday and a year's last 4w bar is a
  day or two long. An unknown event type, or one without a time, is skipped.
- **Rolling out is a Deployment behind its spec, unless a failing current-template pod or a done
  Deployment explains it** (#182, #188): `Rollout::rolling_out(&pods)` is true while the
  generation is unobserved, `updated < desired`, `status.replicas > updated` or
  `available < updated`. The last is excused by a live pod whose sha is the template's (`None`
  never matches) that `health` flags as stuck (the shared `failing`), and none counts once the
  Deployment is done: generation observed, `Progressing` reason `NewReplicaSetAvailable`,
  `replicas == updated`, and a live pod owned by the ReplicaSet that reason's message names
  (a stale reason survives a Recreate rollback and names the old one), or, when no live pod
  names a ReplicaSet, `available > 0`. A stalled or paused Deployment is not rolling out.
  Crash loops, scale-ups and unready pods are health, not progress. The states, what the card
  shows and why: the #188 entry of `plans/unphased.md` and Decided in
  `plans/phase-92-rollout-progress.md`.
- **The kubeconfig names a context's Teleport cluster** (#203): `kubeconfig::teleport_clusters`
  maps each context whose user's `exec.command` is named `tsh` with args `kube credentials …
  --kube-cluster=<name>` (or `--kube-cluster <name>`) to a `Teleport`: `<name>`, the exec's
  `command` as written, its `--proxy` and `--teleport-cluster` when given (either form), its
  `--insecure` and its `env` pairs (`TELEPORT_HOME` for a profile kept elsewhere), which `l`
  passes on; an empty `context` maps to the
  `current-context`'s cluster, as kubectl does. Another exec, no exec, a missing context or user,
  or output that is not JSON maps nothing. When it is read and when the hint shows:
  `src/sources/AGENTS.md`, Deployed.
- **The memory chart reads NerdGraph's flat rows** (`memory.rs`, phases 105 and 106): `newrelic
  nerdgraph query` prints `{"actor":{"account":{"nrql":{"results":[…]}}}}`; `errors[0].message`
  of the answer, when there is one, is the failure shown as it is, else the
  rows are `actor.account.nrql.results` (anything else reads `could not read New Relic's answer:
  expected actor.account.nrql.results`), one object per pod and minute, `beginTimeSeconds`, `facet` (a string,
  or a list whose first value is taken; `podName` when absent) and
  `max.<attribute>` of the `Resource` asked (`memoryWorkingSetUtilization`, or
  `cpuCoresUtilization` for CPU, a percentage of the CPU limit that passes 100 on a burst). A row without a time, a pod or a number (`null`: a minute
  without a sample) is skipped; pods sort by name, samples by time. Values are kept as
  hundredths of a percent (`u32`) so `Input` and `Mode` keep `Eq`. `nrql` escapes `\` and `'` in the cluster,
  namespace and deployment, the NRQL string rules, and asks `LIMIT MAX` facets (NRQL keeps 10 by default). `tests/fixtures/memory.json` is invented.
- **The pod usage reads one row per pod** (`usage.rs`, #282,
  `plans/phase-110-pod-usage.md`): `latest(cpuCoresUtilization)` and
  `latest(memoryWorkingSetUtilization)` FACET `podName` `SINCE 3 minutes ago`, the window of
  `RUNNING_WITHIN_SECS` so a late scrape does not blank a live pod; `latest()` skips nulls. It
  shares `quoted`, the `errors` and results reading and the facet name with `memory.rs`. Each
  value is rounded to a whole percent (`latest.<attribute>`; a negative one reads 0, `null` or
  absent reads `None`), since the pane shows whole percents and picks the colour on what it shows.
  `replicaset_nrql` asks `average(…)` of both FACET `deploymentName, replicasetName` over the same
  window for a card's warning (#283); `parse_replicasets` reads the second facet and rounds alike.
- **A pod is running when its last sample began within 180 s of the read** (`split_running`,
  #279): `beginTimeSeconds` against `MemoryRead::at` (both Unix seconds), not the clock at draw
  time, which covers the still-filling minute New Relic answers `null` for and a late scrape or
  two; every other pod was replaced, and a reading nothing reported in lately is all replaced.
- Deployed, the kubectl calls, their deadline and how the environments are read: see `src/sources/AGENTS.md`.
- Parse leniently: unknown fields ignored, unknown enum values → `Unknown`.
  `tests/fixtures/` carries verbatim `gh` output; refresh it when GitHub changes shape.
  Except `tests/fixtures/health.json`: invented `acme/*` pull requests in the verified shape of
  the health query, like `queue.json`, since this repo has no merge queue to capture from.
- The glyphs and cards that show these states: see `src/ui/AGENTS.md`.
