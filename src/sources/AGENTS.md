# src/sources

How GitHub (through `gh`) and the clusters (through `kubectl`) are reached and what they answer. Rules and working agreements are in the root `AGENTS.md`.

## Data sources (verified 2026-09-10, all through `gh`)

- **My PRs**: GraphQL `search(query: <prs.query>, type: ISSUE_ADVANCED)`. Plain `ISSUE` search
  ignores `OR` and parentheses (the default `(author:@me OR assignee:@me)` returned 0 there); the
  advanced type supports them, dedupes server-side and still accepts plain queries. Useful fields:
  `number title isDraft reviewDecision mergeStateStatus statusCheckRollup{state contexts}`
  `mergeQueueEntry{position state} updatedAt url headRefName repository{nameWithOwner}`.
  `baseRefName` is the branch it merges into, which the details pane names with the pull
  request whose head it is; `isCrossRepository` keeps a fork's pull request out of that match,
  since its head branch lives in the fork.
  `latestOpinionatedReviews(first: 20)` (each reviewer's latest review, a dismissal included) gives
  `PullRequest::approvers`: the authors of its `APPROVED` nodes, in GitHub's order; no author, skipped.
  `changes_requested` says whether any of its nodes is `CHANGES_REQUESTED`.
  `viewerDidAuthor` and `viewerLatestReview{state commit{oid}}` decide the `v` approve offer;
  `id` and `headRefOid` pin the approval it sends.
  `timelineItems(last: 1)` of the merge queue's add and removal events is the last of them
  (`model::health::event` reads it), which tells a watch a kick from another removal; it kept
  the query's cost and time (`plans/phase-86-watch-merge.md`).
  `contexts` is a union of `CheckRun` (`name status conclusion detailsUrl`) and
  `StatusContext` (`context state targetUrl`). `mergeStateStatus` is often `UNKNOWN`
  (GitHub computes it lazily): show it as `—`, never as an error.
  **Every page of checks is read.** `contexts(first: 100)` is GitHub's cap, and its order is not
  by time: it groups checks by name with the older run first, so a cut at 100 can drop the newer
  half of a pair and let the old result win. `fetch::read_remaining_checks` follows
  `pageInfo.hasNextPage` with `queries/pr_checks.graphql` (`node(id:)`, so the e2e shim's
  `repository(owner` route never catches it), up to `MAX_CHECK_PAGES` extra pages per pull
  request, before parsing. A failed page fails the column, which keeps its last rows.
- **My PRs fetches one tab at a time.** `fetch_prs(gh, config, tab, pages)` runs the query and limit
  of `config.prs.tabs()[tab]` (a tab without a `limit` takes `[prs].limit`; with no
  `[[prs.tab]]`, `[prs].query` is tab 0).
  **`limit` is the page size, and a fetch reads `pages` pages** chained by `after` and
  `pageInfo.endCursor` (`src/sources/fetch/prs.rs`, #259), stopping at `hasNextPage: false`, since
  GitHub answers `HTTP 504` past about 35 pull requests a page on repositories with many checks.
  It returns `model::prs::Prs`: the rows (one repeated on two pages kept once, each with the
  page it was read on in `PullRequest::page`), `issueCount` of
  the first page (the row count when missing), whether more exist, and the pages read for (fewer when the last page came first). A
  failed first page fails the fetch; a later one ends the read there and the result carries the
  pages that loaded and the failure (`Prs::failure`), so one failing page cannot stop page 1
  from refreshing. The page count per tab is `refresh::Pages` (see the My PRs pages
  bullet of `src/app/AGENTS.md`). `refresh::spawn` takes the number of tabs to sweep:
  My PRs passes every tab when `[prs] background_tabs` is on (the default), else one. Each
  sweep fetches the tab last asked for, then the others in config order, so one fetch per tab
  per `refresh_secs` (a fetch can take more than one call, see the pages of checks above); with it off the number of `gh` calls does not grow with the tabs. The
  refresh channel carries a tab index and in a burst the last tab wins.
- My PRs, how the checks are deduplicated and what the card's check state reads: see `src/model/AGENTS.md`.
- **Merge queue**: one query per repo (`src/sources/queries/queue.graphql`) plus one REST call
  `repos/{r}/actions/runs?event=merge_group&per_page=30`; runs are matched to entries by the
  `pr-<N>-` segment of `head_branch` and the newest run wins. The REST call is optional: a
  failure leaves the entries with the rollup state from GraphQL. A repository without a queue
  (`mergeQueue: null`) parses to an empty `Queue` with `absent` set, not an error
  (`tests/fixtures/queue-none.json`). `tests/fixtures/queue.json` is
  **synthetic** (built from the schema; no public repo with a queue was at hand) and
  `queue-empty.json` is a real empty response.
- **Merge queue schema**: `repository.mergeQueue.entries` (`position state enqueuedAt
  estimatedTimeToMerge solo jump headCommit{oid} pullRequest{id headRefOid number title author}`).
  `headCommit` is the commit the merge group tests, not the pull request's head: the queue's
  writes pin `headRefOid` and name the pull request by its node `id`; either missing parses as
  empty and dims the queue's offers.
  Entry `state` ∈ AWAITING_CHECKS | LOCKED | MERGEABLE | QUEUED | UNMERGEABLE. The
  merge-group workflow runs (`gh run list --event merge_group`) live on branches
  `gh-readonly-queue/main/pr-<N>-<base sha>`; their `displayTitle` is the workflow name.
  Rulesets returned nothing for the probed repo (classic protection); the GraphQL object is the source.
- What a merge-group run means for its queue entry (`attach_runs`): see `src/model/AGENTS.md`.
- **Main builds**: `repos/{r}/actions/workflows/{id or file}/runs?branch={branch}&event=push&per_page=N`.
  `{branch}` is `branch` under the `[[repo]]` when set, else the repository's `default_branch`,
  read once from `repos/{r}` after the workflow resolves and cached on `BuildsSource` beside it.
  A failed lookup, or an answer without a `default_branch` string, is the column's error and is
  not cached, so the next fetch asks again; an empty column would read as "no builds". The
  branch is percent-encoded except `/`, so `+`, `&` and `#` reach GitHub as written. A blank
  `branch`, or one with spaces around it, is refused at load. The demo answers `repos/{o}/{n}` with `main`, and so does the e2e
  shim's `api repos/*` route. `Builds` carries the branch it read, so an empty column says
  `no builds on <branch>`: GitHub answers a branch with no push runs (a typo included) with
  zero runs, not an error.
  `main_workflow` may be a display name (resolved once through `actions/workflows?per_page=100`,
  matched on `name` or the file basename) or a `.yml` file used directly. The default `CI/CD`
  also tries `cicd.yml`, `CI`, `ci`, `ci.yml`, `build`, `build.yml`, `main.yml` in that order
  (`fetch::DEFAULT_WORKFLOWS`) so an unconfigured repo usually finds its build workflow. Each run's PR comes
  from one batched GraphQL query for all the runs, and from REST for whatever that did not
  answer (see the `Pulls` note below; rebase merges have no `(#N)` suffix, which is
  why this repo's own runs exercise the fallback). `updated_at` stands in for the finish time;
  running and queued runs show elapsed time instead. `tests/fixtures/runs.json` and
  `commit-pulls.json` are real captures from this repo.
  Many workflows run on main (`issue_comment` bots, per-app deploys), so the build workflow is
  per-repo config (default `CI/CD`).
- Jobs (`repos/{r}/actions/runs/{id}/jobs?per_page=100`, `fetch::fetch_jobs`): see `src/app/AGENTS.md`; the parsing is in `src/model/AGENTS.md`.
- **Deployed**: `kubectl --context C -n NS get deploy D -o json --request-timeout=10s`
  per `[[repo.deploy.env]]` (the image is `.spec.template.spec.containers[0].image`); verified live 2026-09-10: the tag is the bare 40-hex commit sha
  (a GitOps image updater writes it; preview deployments use `<label>-<sha>`, which
  `sha_from_image` also accepts). Errors are per row, never per column: an expired session
  or a missing deployment (`Error from server (NotFound): deployments.apps "x" not found`)
  marks that env `✗`, keeps its last known sha/PR (`keep_last_known`) and shows the
  message in the footer when the row is selected. The row glyph is `✓` at main, a yellow `◐`
  when behind or rolling out (deliberately not the `●` that means "running" in Main builds),
  `○` for a sha whose distance is unknown (below), and `✗` on error. `behind_main` is the sha's
  index in the deploy repository's Main builds tab (0 = `at <branch>`, the branch that tab
  read), so it needs that column loaded.
  **A sha older than the loaded builds is compared** (#221, #229): `queries/history.graphql`
  walks the oldest loaded build's history 100 commits a page (`fetch::fetch_compare`, the
  `compare` worker, `model::history::FirstParents`), following first parents only, so a
  merge-commit or rebase-merge repository counts its merges, not every branch commit. The REST
  compare it replaces made GitHub build the file diff, megabytes for an old build. `↓N` is that
  build's index plus the first-parent commits down to the sha, so it continues the list's count
  (the list counts runs, one per push to main), and the committer date of the oldest of them
  is the age. The walk stops at the sha, at a first-parent commit older than the sha (off the
  branch, e.g. a preview, or newer than that build), at the end of the history, or after 10
  pages (1 point each), where it answers `TooFar`; the query is written `repository(name:` so
  the e2e shim's queue route misses it. The answer is kept per Main builds tab and sha (two
  `[[repo]]` of one name on two branches are two tabs) with the head it was read under, and
  `↓N` is that head's index plus the count then, so a new build adds one without a call; it is
  asked again only when the build it was compared with leaves the list, and the old answer
  shows until the new one lands; an answer that lands after that build left is asked again at
  once. A `TooFar` or off-branch answer is kept when that build leaves, since such a sha only
  falls further behind; `r` and `R` drop it. One compare is in flight at a time, so a rate limit stops the rest; an entry in flight
  survives the prune, so a sha that changes under it waits for it. A row in error keeps its
  answer and is never asked for. `○` stays for a sha off the first-parent line, `TooFar` and a
  failed compare. A failed compare is asked again when that Deployed tab next lands, then after
  1, 2, 4, 8 and 15 minutes while it keeps failing (an answer starts over); a commit or a
  repository GitHub does not know waits for another oldest loaded build. `r` on Deployed and `R`
  clear both. A `RateLimited` one reads `gh api rate_limit` (free): with no GraphQL call left it
  pauses every compare until that reset, but at least 60 s (a local clock ahead of GitHub's would
  otherwise see a reset already passed), else for 60 s, and the first tick after the pause asks
  again.
  kubectl may itself start a teleport browser login when the session is expired; `DEADLINE` (below) returns the row to an error instead of hanging, and it kills that
  login with kubectl, so a login cannot be finished through conveyor: log in from a shell.
  **A logged-out row on a Teleport context says how** (#203, #229, phase 103): every fetch
  runs `Kube::kubeconfig` (`kubectl config view -o json`, a local read; kubectl merges
  `KUBECONFIG` the way it does for the call itself) once, and every row on a context whose
  cluster `src/model/AGENTS.md` names carries it in `teleport`, so `S` can offer `l`
  on it. Only a row that is logged out (`Deployment::logged_out`: its Deployment call timed out
  or failed naming `Active profile expired` or `executable tsh failed`, since an expired `tsh`
  session often fails at once instead of hanging) draws `logged out? tsh kube login <name>`. A
  kubeconfig that cannot be read or parsed names no cluster and fails nothing. `l` reads and
  sets kubectl's current-context (`KubeContext`: `kubectl config current-context` and `config
  use-context`, through `CliKubectl::run` like every call) and holds the Deployed reads while tsh
  runs (`kube::hold`; `DeploySource::fetch` waits while held): `src/app/AGENTS.md`, `l`.
  **The request timeout is not a limit on the call, so the process has one.**
  `--request-timeout=10s` bounds one HTTP request, and kubectl retries API discovery: against a
  proxy that stopped answering, each call took 40 s (three failed attempts 10 s apart, then the
  error) and the column sat on `fetching…`. `CliKubectl::run` hands kubectl to `runner::run`
  (`runner.rs`, shared with `CliGh`), which spawns it in its own process
  group (`process_group(0)`), drains both pipes on threads and at `kube::DEADLINE` (15 s) kills
  the **group** (`kill -KILL -- -<pid>`, the one way to signal a group without a new
  dependency or `unsafe`): the row reads `kubectl did not answer within 15s` and the log line
  ends in `timed out`, followed by `: <stderr lines>` when kubectl had said anything, so the
  log still shows why. The pipes are bounded as well: a helper that outlives kubectl (a login
  plugin) keeps them open, which is what `Command::output()` waits for. Once kubectl has exited,
  its output gets `DRAIN` (500 ms) to arrive; after that the group is killed, which closes the
  pipes, and **kubectl's own answer is used**: its stdout and exit status when it succeeded,
  its stderr as the row's error when it failed. The first cut called that case a timeout and
  threw the answer away. Killing the group, not the process, is what ends a helper: left alive
  it kept one process, two reader threads and two pipes per call for as long as it ran, every
  refresh. A helper that moved itself to another session (`setsid`) escapes the kill; only
  then is an exited kubectl reported as a timeout. The flag stays: it is
  what makes one slow request fail with kubectl's own message before anything is killed.
  **A row's error is what kubectl said, minus its klog lines.** kubectl prints its client-go
  log first on stderr (`E1109 20:36:29.585690   14272 memcache.go:265] "Unhandled Error" …`),
  and a card truncated to its width showed only that. `kube::said` drops lines shaped like
  klog (a severity letter, four digits, a space, and a `.go:` source) unless nothing else is
  left; the log file keeps every line.
- Deploy health, the second kubectl call per environment and how its answer is judged: see `src/model/AGENTS.md`.
- **Deployed, how the environments are read:**
  **The environments are read at the same time.** `DeploySource::fetch` gives each environment
  a scoped thread (`std::thread::scope`) for its two kubectl calls, the Deployment then the
  pods, and builds the rows on the fetcher thread once every thread is back, in config order.
  The sha → pull request lookup runs there, after the threads, so `Pulls` and `gh` stay
  single-threaded and the row order never depends on which cluster answered first; `Kube`
  implementations must be `Sync`. They were read one after another until v0.23.2, so every
  unreachable environment added its own wait in front of the healthy rows. The kubectl part
  of a fetch now takes as long as its slowest environment (the pull request lookup follows:
  one batched call for the shas not seen before, none when all are cached): about 15 s when a Deployment call hangs
  (`DEADLINE`, plus up to 500 ms to collect stderr; the pods call is skipped when the
  Deployment call fails), about 30 s when a Deployment call answers and its pods call hangs,
  however many environments are down. The rows still land together: a healthy row waits for
  the slowest one, because a column takes all its rows in one `Rows::Deployed`. A panic in a
  reader thread is passed on to the fetcher thread (`resume_unwind`), as it was when the read
  ran there, which catches it: the whole column shows `crashed: <msg>` for that fetch. With an
  expired session every environment's kubectl starts at once, so a login plugin may be started
  once per environment at the same moment. A row whose Deployment call
  failed keeps its last sha and pull request (`keep_last_known`) but not its last health or
  pods, which would be stale under the `✗`. Only `matchLabels` is used, so pods of another
  workload sharing those labels are listed too. The details pane lists the target
  (`context / namespace / deployment`), the replica counts, every failing condition (not `True`, or `ReplicaFailure` that is `True`; yellow, red only
  while nothing serves),
  and one line per pod (status, restarts, age, sha8; red `✗` only for a stuck pod, yellow `●`
  for one that is merely starting, grey `⊘` for a terminating one, grey `○` last for a `Failed`
  or `Succeeded` one) with `last exit: OOMKilled (137) · <waiting
  message>` under a stuck one. `tests/fixtures/deployment.json` and `pods.json` are
  **synthetic**: the only clusters at hand are private.
- **sha → pull request** goes through `fetch::Pulls`; `BuildsSource` and `DeploySource` each
  own one, so the same sha is asked for once per column and each keeps its own retry
  window. Deployed has one `DeploySource` per tab, so one `Pulls` per deploy: two deploys of
  one repository each look a new sha up, one extra `gh` call per new sha per extra tab (an
  accepted cost; the answers are the same).
  **All the shas of a fetch are asked for in one GraphQL call first** (`Pulls::prefetch`, since
  v0.24.2): `repository { c0: object(oid: "<sha>") { ... on Commit { oid
  associatedPullRequests(first: 1) … } } c1: … }`, built in `commit_pulls_query` and read by
  `model::builds::parse_commit_pulls`, which matches answers by `oid`, not by alias. One `gh`
  call per commit cost about 0.5 s of process start and connection each: 30 builds took 24 s
  on the first load, the batch 2.3 s and one rate-limit point (100 commits, the `per_page`
  cap: about 2 s). Only shas not answered by the cache go in (unknown, or a miss older than
  `MISS_RETRY`), once each, and only 40-hex ones: a malformed oid fails the whole query. Per
  commit: a pull request is cached as a hit, with `[bot]` appended to a `Bot` author because
  GraphQL gives `dependabot` where REST gives `dependabot[bot]`; `nodes: []` goes straight to
  the `(#N)` fallback below without the REST association call, and the outcome is cached as
  for REST; a commit the batch did not answer for (`null` for one GitHub does not know, `{}`
  for an oid that is not a commit, a sha kept out of the query) is left to `for_sha`, which
  asks REST as before. **A batch `gh` refuses is not an answer**: nothing is cached and
  `for_sha` makes no REST call for those shas in that fetch (`Pulls::refused`), so a rate
  limit cannot turn one call into one per commit; the next fetch asks again. The price,
  accepted: while GraphQL is refused and REST is not (they have separate budgets), a commit
  not seen before shows no pull request until a batch gets through; cached hits stay.
  Known and left: a commit the batch answers `null` for, whose REST call answers 422, is
  cached by neither and costs one batch plus one REST call per refresh (a Deployed image
  built from a commit the repository does not have); and an upper-case sha misses the
  lower-case `oid` of its answer and is asked through REST. The query reads
  `repository(name: $name, owner: $owner)` on purpose: the e2e and screenshot shims route
  `repository(owner` to the queue fixture, and this way the batch falls to their default
  route, answers nothing, and every sha takes the REST path there.
  The REST order, for a sha the batch left alone, is: `repos/{r}/commits/{sha}/pulls`; then, only when that did not parse to
  a pull request (an empty array, but also a non-array or a first entry with no numeric
  `number`), the `(#N)` the caller already knows (`Build.pr_number`, off
  the run's squash title) or else a read of `repos/{r}/commits/{sha}` to take `(#N)` from the
  first line of the message; then `repos/{r}/pulls/{N}`, which is **accepted only if its
  `merge_commit_sha` or `head.sha` is that sha**, so a cherry-pick that kept an upstream squash
  subject cannot attribute the wrong pull request to a row.
  An error from `gh` on the **association** call is not an answer: it returns immediately
  without the fallback, so a rate limit cannot triple the call volume, and nothing is cached.
  An error later in the chain (the commit read, the pull read) is indistinguishable from a
  miss and does suppress the row for one window.
  A hit is cached for the life of the process. A miss is cached for `MISS_RETRY` (120 s) and
  then asked again — the middle ground that fixes the original bug without the cost. Caching a
  miss forever froze `no pull request found for this commit` on a Deployed row read seconds
  after a rollout, because GitHub can briefly report no associated pull request for a commit a
  merge queue has just landed, and only a restart cleared it. Never caching a miss instead cost
  up to two extra calls per unresolved row per refresh **forever**, which on a repo whose main
  branch carries direct pushes ran to thousands of calls an hour against a 5,000/hour limit.
- **Merge queue health** (`H`, `health.rs`, `queries/health.graphql`, verified 2026-12-02 on
  public repositories): `search(type: ISSUE, first: 100)` for `repo:<r> is:pr
  updated:>=<period start>` with each pull request's `baseRefName` and `state` (#211: a merge
  skips the queue only on a base the reading saw queued, and only an open one is still queued)
  and its `timelineItems(last: 100)` of
  `ADDED_TO_MERGE_QUEUE_EVENT`, `REMOVED_FROM_MERGE_QUEUE_EVENT` (`reason`), `MERGED_EVENT`,
  `PULL_REQUEST_COMMIT` (`commit.committedDate`: it has no `createdAt`) and
  `HEAD_REF_FORCE_PUSHED_EVENT`. An event updates its pull request, so `updated:>=` finds every
  one with an event in the period; events are then kept by their own times. Search answers at
  most 1,000 results, so a window whose first page counts more is split in two halves by time
  (`updated:<a>..<b>` for the older, `>=` kept by the newer) down to a minute, and
  each window is paged by cursor, at most 10 pages; both bounds are inclusive, so pull requests
  are deduplicated by number. `fetch_health` reports one `Progress { done, total, waiting }` per
  change: pages read, pages read plus pages owed plus windows unread, and whether it waits out
  the rate limit. Accepted: a pull request with more than 100 such events
  keeps its last 100, and a kick whose add fell out of them is not counted; one updated while the windows are read can move between them and be
  missed; a window still over 1,000 at a minute is read to 1,000. Each call is a read (30 s).
  A closed period (last year) adds ` created:<=<period end>` to every window (`until`), since a
  pull request with an event in it may have been updated after it ended: the windows still split
  on `updated` from the period start to now, so they cover every pull request with an event in
  the period, and the bound only lowers each window's count. **Four calls run at once**
  (`IN_FLIGHT`, `health page` threads in a `thread::scope`): one coordinating loop hands out one page per
  window at a time, so a window's pages and its split stay one after another while windows run
  side by side; it alone counts `done`, keeps the pull requests (by number) and reports, so the
  count goes up by one per page and the reading equals one search read to its end. A
  `RateLimited` answer drops the read to one call in flight for good and takes the next step
  of the ladder of waits (`RATE_LIMIT_WAITS`: 1, 2, 4, 5 minutes, then 5 again; `gh` shows no
  `retry-after`, and GitHub says wait at least a minute, then longer). The limited page becomes
  the probe: after the wait it goes out alone, and pages limited meanwhile queue behind it
  (`held`) with no wait of their own. The probe answering resumes the queue; limited again, it
  takes the ladder's next step, which never restarts within a reading; a fifth limit in one
  reading fails it. **The limit outlives the reading** (#177): `Pace::rate_limit` keeps until
  when it lasts and the step reached, one per health worker, because a new reading that started
  over sent four calls into a spent limit on every period switch. A reading started before that
  time sends its first page alone after what is left (at most the wait kept, so a clock set back
  cannot stretch it), `waiting` from its first report unless a newer reading is already asked
  for; once that page answers, after network retries too, it goes back to four calls unless it
  was limited itself. A limit after it ran out takes the kept step, unless it ended more than
  the largest step (5 minutes) before the reading started, which starts from 1 minute (#218); a
  page sent after a wait answering clears the kept limit unless a newer one replaced it (the
  writer's catch-up search shares it), so a clock set back during it costs one wait, not one per
  reading; that page, or any page while no limit runs, puts the kept step
  back to 1 minute for the next reading only (a page in flight when the limit hit does not): a further limit in the same
  reading climbs from the reading's own step, so the ladder never restarts within a reading. A
  reading that fails on its fifth limit still keeps the wait it would have taken. Each report
  is one `Progress { done, total, waiting }`, `waiting` true from the limit until the probe
  answers or is lost to the network. A page lost to the network (`Offline`, `TimedOut`,
  `HTTP 5xx`, or `CUT_SHORT`: `connection reset` or `refused`, `i/o timeout`, `TLS handshake
  timeout`, `unexpected EOF`, `stream error`, `Client.Timeout`) is asked again after 2, 4 and
  8 s, keeping the pages already read; any
  other failure, a panic included, fails the reading. Waits go through `Pace::wait` in slices of
  a second with `still_latest` checked between them, so tests wait for nothing. Each page costs
  1 point (numbers: `plans/phase-84-health-parallel.md`).
  `worker::read_health` reads a key only while it is `App::health_latest`, the latest read asked
  for, checked between calls, so a call already running finishes first (up to its 30 s
  deadline): a read queued or in flight behind a newer request ends as `News::Abandoned`, never
  as a partial reading, so the newer one is not stuck behind minutes of calls.
- **Merge queue health keeps ended UTC months on disk** (`health_cache.rs`, #207,
  `plans/phase-94-health-cache.md` holds every state): `$XDG_CACHE_HOME/conveyor/health/<owner>/<repo>/<yyyy-mm>.json`
  (`~/.cache` when unset, empty or relative; no cache when `HOME` is not absolute either, never a
  path under the working directory), directories `0700` and files `0600`, since they name
  repositories. `read_cached` takes, from the UTC month holding the period's start, each month
  that ended at least 24 hours before `now` and loads, up to the first gap, and asks
  `fetch_health` from there: the first month's own start when it ended `SETTLE` ago and the
  cache can be written (so a period whose local start falls inside it still writes it, at the
  cost of reading that month whole once), else the period's start, never writing that month,
  since widening a month that cannot be written yet would repeat on every reading; a closed period's `created:<=` is rounded up to its UTC month's end
  once that month is closed. A reading `Found::whole` (not abandoned, not failed, no window over
  the cap at a minute) writes every closed month it covered from its first second. The worker
  answers with the reading (`News::Read`) and hands a `worker::Writing` to the health writer
  thread (`main`), so a request never waits behind a write; there `worker::write_health` has
  `Keep::write` run one more whole search for
  `updated:>=<the reading's start less MOVED_MARGIN>` (5 minutes, for the search index's lag),
  since a pull request updated while the windows were read can move into a window already read,
  merges it in and writes. That search failing writes nothing. The write is not cancelled by
  stepping to another period, only by quitting (`health_latest` set to `None`) or a new request
  for the same key (`App::health_asked`, counted per key, so a request for another key never
  cancels it); `R` goes through the health worker (`HealthAsk::fresh`,
  `worker::reread_health`), whose `HealthCache::forget` takes the cache's lock, which a write
  holds while it checks it is still going and stores, so a write never lands after the files
  were deleted. A month file is written to `<yyyy-mm>.json.<pid>.tmp` beside it and renamed
  over it, so a reader never sees half a file and a link planted there is replaced, not
  written through; `forget` also deletes every `.tmp` file of the repository, which a quit
  during a save leaves behind. A cache that cannot be written gets no save, so a reading sends
  no catch-up search for it. A month file keeps the whole
  timeline and the base of every pull request with an event in it, so a stay's end, a merge
  after a kick and the add before a merge read the same from disk as live; a pull request read
  from disk only is closed (`open` false), a live one gives its own state and base. A month
  where an open pull request's add has no end yet, or its kick no merge or push after it, is
  left to a later reading until it ended `SETTLE` (7 days) ago. Cached and live pull requests
  merge by number, events deduplicated. A file names `VERSION`: bump it with any change to the
  health query, its parser or what a file keeps, since a file of another version is ignored,
  never mixed in. A file that does not load is read again from GitHub; a write that fails is a
  no-op. The demo has no cache.
- Lenient parsing: see `src/model/AGENTS.md`.

## The demo (`--demo`)

- **`Demo` is both `Github` and `Kube`, and reaches nothing.** It answers from JSON under
  `src/sources/demo/` (`include_str!`), which `scripts/screenshots.sh` also draws. A
  string `ago:<secs>` becomes the UTC time that many seconds before the call, so ages stay alive
  across refreshes. `graphql` matches `PRS_QUERY` (`review.json` when `q` holds
  `review-requested`, else `prs.json`), paged by `first` and `after` (the cursor is the offset,
  `issueCount` the number of all its nodes), and `QUEUE_QUERY` (the queue only for
  `name = "webapp"`, `mergeQueue: null` for `name = "docs"`, an empty queue for any other
  repository) and answers any other query with
  a `repository` holding no commits, so `Pulls::prefetch` falls through to REST
  `commits/{sha}/pulls`, which `pulls.json` answers by sha. `rest` routes by path segments;
  jobs exist for any run id, failed for 1 and 311, running for 2, 4, 312, 313 and 314, and
  start and end with their run (the table in `jobs`).
- **The fixture tells one story.** My PRs are `me`'s and still open, so none of them is a
  Main build; the one queued (`#4827`) sits at the same position in `queue.json`, and each
  merge-group run's `pr-<N>-` branch names its entry. The failing check of `#4821` carries a
  finished failing suite with a run id, so `S` offers `f`. The mine tab is all `viewerDidAuthor: true`, so `v` is dim
  there; the review tab is someone else's, so `S` offers `v`. A run's jobs sit inside its times
  and its failed log names that run's own failure. `tests/demo.rs` holds these
  agreements; a fixture change that breaks one fails there.
- **`Kube` answers per deployment, then environment name** from `deployments.json` and
  `pods.json` (`api` in four environments, `worker` in staging and prod, the second Deployed
  tab); any other environment (`uat`) times out like a hung kubectl, and `kubeconfig.json` gives
  its context a `tsh` exec, so the demo shows the login hint below a timed-out row.
- **`newrelic` answers an invented hour** (`demo/memory.rs`): three pods of the queried container
  from minute 22 and two of an older ReplicaSet replaced at minute 24, one sample a minute up to
  the demo's clock, under the key of the aggregate the query asks; for memory one of them climbs,
  for CPU one bursts past 100 %, so `docs/memory.png`, `docs/cpu.png` and `docs/pods.png` show a
  deploy inside the hour. `demo/config.toml` sets its own `[newrelic] account_id` and
  a `newrelic_cluster` on every environment but `dev`, so `dev` shows the dim offer. A
  `latest(…)` query (the pod usage) is answered with fixed values for the three `api` `staging`
  pods of `pods.json`, 12/41, 78/88 and 134/97 (CPU/Mem), so `docs/usage.png` shows four bands.
  An `average(…)` query (a card's warning) answers `api` staging's current ReplicaSet at CPU 97
  (its old one hot too, which must not show) and `api` prod's, whose two pods `pods.json` lists,
  at memory 88; the staging and prod pods carry their ReplicaSet in `ownerReferences`.
- **Every write and the checkout fail with `demo: nothing was changed`**, which marks the card
  like any failed write. `log_failed` answers `sessions.log` for run 311 and `failed.log` for any other run, in
  `gh`'s tab-separated shape.
- **The health query** answers invented history for `acme/webapp` (`demo/health.rs`: up to
  two pull requests an hour over the two years before the call, so last year is always whole;
  about 12% kicked, 40% in flaky spells fixed to UTC days, about 1 in 37 merged into `main`
  without the queue; `state` is `MERGED` once merged, else `OPEN`), and no pull request for any other
  repository. It honours the query as GitHub does: only the pull requests updated in the
  `updated:` window and created by the `created:<=` bound, 100 a page, the cursor being the
  offset, so `fetch_health` splits and pages it as it would a real queue. Every pull request,
  its number and its events come from its UTC hour alone, so two calls of one reading agree.
- **`CONVEYOR_DEMO_NOW` (RFC 3339) stops the demo's clock** at that time: `events::now`, which
  the fetchers, the ticks and `Demo` read, returns it for the whole run, so the screenshots never
  drift; a value that is not a time exits 1. Outside `--demo` it is never read.
- **`demo::config` keeps the user's config and replaces `[prs]`, `[[repo]]` and `[newrelic]`** with
  `demo/config.toml`; `[ui]`, `[keys]` and `[prs] limit` still apply, the last so a small page
  walks the demo's pages (the demo tabs set none). The demo runs with `Log::default()`: no
  log file is opened, rotated or written.

## Behaviour that is easy to break

- **Every `gh`, `kubectl`, `argocd` and `newrelic` call is logged, nothing else from them.** `CliGh::exec`,
  `CliKubectl::run`, `CliArgocd::sync` and `CliNewrelic::nrql` time the spawn and hand the raw `Output` to `Log::call`: argv (a
  `query=` argument becomes `query=<N chars>`), milliseconds, then `ok`, `exit N: <stderr lines
  joined by |>`, `timed out[: <stderr lines>]` (`gh`, `git`, kubectl or `argocd` killed at its deadline) or `did not start: <err>`. Stdout is never written: it is megabytes of JSON and
  the job logs. A new runner of an external program takes a `Log` the same way. The file is
  `<program>.log` after `argv[0]`, so `conveyor` and `conveyor-dev` keep separate files; only
  the TUI opens it (and rotates the old one to `.1`), so `conveyor config` and `conveyor log`
  never touch it. A log that cannot be opened is a silent no-op. The file is created `0600`
  (it names repos and kube contexts). `log::path` returns `None`, and the log stays off, rather
  than build a path relative to the working directory from a base it derived: an empty
  `CONVEYOR_LOG` counts as unset, a relative `XDG_STATE_HOME` is ignored (the XDG spec says so) and
  a non-absolute `HOME` gives up. A relative `CONVEYOR_LOG` is an explicit choice and is used as
  given.
- **Every `gh`, `kubectl`, `argocd` and `newrelic` is spawned under one lock.** `sources::spawning()` is held across
  the `spawn()` call and nothing else, in `runner::run`, which `CliGh`, `CliKubectl`, `CliArgocd` and `CliNewrelic` call. On macOS
  Rust creates a child's pipes with `pipe()` and marks them close-on-exec afterwards, so a
  thread that spawns at that instant hands its child the other child's pipe ends (Linux has
  `pipe2(O_CLOEXEC)` and is immune, so CI cannot see it). The pipe then stays open for as long
  as the child that inherited it runs. Measured after the environments went parallel in
  v0.23.2: a healthy environment read `kubectl did not answer` in about 9 of 100 fetches while
  another one hung, and a `gh` call started next to a hung one waited for it. The four fetcher
  threads all spawn at startup and on `R`, so `gh` had this race before the parallel read too.
  A new runner of an external program whose output is read must spawn under the same lock.
  `open`/`pbcopy` and the `kill` behind the deadline do not: they exit in milliseconds. Known
  and left: `pbcopy` is fed through a pipe, so a `gh` or `kubectl` spawned in the same
  microseconds as a `y`/`Y` press inherits its write end and the copy blocks the UI until that
  child exits.
- **A failure records its kind.** The `Github` and `Kube` traits and everything in `fetch.rs`
  return `Result<_, Failure>` (`failure.rs`): the message, printed unchanged by `Display`, and
  a `FailureKind`. The rules, tried in this order:

  | Kind | Recognised by |
  | --- | --- |
  | `ProgramMissing` | spawning `gh`, `git`, `kubectl`, `argocd` or `newrelic` fails with `NotFound` (`From<io::Error>`) |
  | `RateLimited` | `gh` failed and its stderr holds `rate limit`, in any case |
  | `NotSignedIn` | `gh` failed and its stderr holds `gh auth login` or `HTTP 401`; `argocd` failed with its not-logged-in forms (below) |
  | `Offline` | `gh` failed and its stderr holds `error connecting to` or `dial tcp`; `argocd` failed with its network forms (below) |
  | `TimedOut` | a `gh`, kubectl or `argocd` deadline killed the process (`Failure::timed_out`, `Failure::unanswered_by`) |
  | `Other` | anything else, and every `From<String>`: a parse error, a message conveyor wrote |

  Only a failed `gh` is classified by its text (`Failure::said_by_gh`, through `Tool::said`),
  and `argocd` by its own table (below);
  `git` and `kubectl` exits read `Other`, kubectl's connection errors included (their wording
  is in `plans/phase-47-failure-kinds.md`). A helper that rewrites a message calls
  `Failure::reworded`, which keeps the kind. The status code is no key: a 403 is also a
  permission error and GraphQL answers a rate limit with 200, so the rule reads the words.
  Nothing draws a kind yet; every card, footer and log line reads the message as before.
- **`gh` never inherits the terminal.** `CliGh::exec` gives it a null stdin, so a `gh` that
  wants to prompt (no auth, `HOME` pointing elsewhere) fails fast instead of hanging the
  fetch thread behind `fetching…`.
- **Every `gh` call but the checkout has a deadline.** A stalled connection, a hung proxy or a
  credential helper used to hold `gh` (and the fetcher or worker thread waiting on it) for as
  long as it ran: the column stayed on `fetching…` and `r` did nothing, and one hung merge held
  every later merge of the session. `CliGh::exec` runs `gh` through `runner::run`, the same
  process group, pipe draining and group kill as kubectl (above). A read (`graphql`, `rest`,
  `current_repo`, `pr_state`: `gh pr view <N> -R <repo> --json state --jq .state`, which a
  watch sends once when its pull request leaves its tab) gets `github::READ_DEADLINE` (30 s) and fails as `gh did not answer within
  30s`; the column keeps its last rows and the next interval or `r` tries again. `log_failed`
  (`gh run view --log-failed`) downloads the whole run's log, which on a slow link can take
  longer than a read, so it gets `WRITE_DEADLINE` (60 s) and fails as `gh did not answer within
  60s`. A write (`merge`, `update_branch`, `change_status`, `rerun_failed`) gets
  `WRITE_DEADLINE` too, and since GitHub may have done it anyway, it fails as
  `Failure::unanswered(aftermath, secs)`: its message is `may be merged: no answer in 60s` and
  it carries `Unanswered`, the wording per write (`Aftermath::wording`) and the seconds, so the
  card, the footer and the details pane each word it themselves. The app treats such a write as
  uncertain, not failed (see the failed writes bullet of `src/app/AGENTS.md`). The checkout (`git remote -v`, `gh pr checkout`) has
  none: a fetch over ssh can take long on a large repository, and nothing on GitHub changes
  that `r` would show. **Only a call with a deadline gets a process group of its own**: the
  group exists so the deadline can kill it, and a checkout in one would put `ssh` in a
  background group, stopped at a passphrase or host-key prompt on `/dev/tty` where nobody can
  answer it. Without a deadline `runner::run` waits for the pipes as `Command::output()` does
  (see the known limit in `AGENTS.md`).
  **A call in a process group of its own outlives a closed terminal.** The terminal's hangup
  goes to its foreground process group, which conveyor is in and a `gh` or kubectl with a
  deadline is not, so closing the terminal while one hangs leaves it running until it exits by
  itself; a call that answers, or reaches its deadline before conveyor exits, does not. Known
  limit (`AGENTS.md`).
  Tests shorten the deadlines with `CliGh::with_deadlines(read, write)`.
- **`argocd` syncs, and is spawned like kubectl** (`argocd.rs`, `CliArgocd`). `S` then `u`
  runs `argocd app sync <app> --async` through `runner::run` with a null stdin and
  `argocd::DEADLINE` (30 s: `--async` returns once the server took the sync, and a sync runs once,
  by hand, unlike kubectl's refresh), logged as `argocd`. Its errors are reworded into what to do
  next, tried in this order on stderr, any case: the network forms `dial tcp`, `no such host`,
  `i/o timeout`, `context deadline exceeded`, `code = unavailable`, `connection refused` read
  `can't reach ArgoCD: connect to the VPN and retry` (`Offline`; a bare `timeout` would match an
  app named `timeout-svc`); `code = unauthenticated`, `token is expired`, `argocd login`, `server address
  unspecified` read `not logged in to ArgoCD: run argocd login <server>` (`NotSignedIn`), the
  first as `code = unauthenticated` so an app named `unauthenticated-*` does not match;
  `code = permissiondenied` (ArgoCD's RBAC, not the OS's `permission denied` on a local file)
  reads `ArgoCD refused the sync of <app>: check the app name or ask for sync access`, since
  ArgoCD answers a missing app the same way; anything else is argocd's first
  fatal line (`FATA[` or `level=fatal`), else its last line that is no warning (`WARN[`,
  `level=warning`: the grpc-web hint comes first), else `argocd exited with <code>` or `argocd
  stopped by a signal`. Not found on PATH reads `argocd not found on PATH; install the argocd
  CLI`. The deadline is `Failure::unanswered_by` (`Unanswered::program` is `argocd`), worded
  `can't reach ArgoCD: connect to the VPN and retry; the sync may have started`. The patterns are the issue's; no real
  `argocd` was run. Tests use an `argocd` shim (`tests/argocd.rs`, `tests/e2e/argocd.rs`).
- **`newrelic` reads the memory chart** (`newrelic.rs`, `CliNewrelic`, phases 105 and 106). `S`
  then `g` runs `newrelic nerdgraph query 'query($id: Int!, $q: Nrql!) { … nrql(query: $q) {
  results } … }' --variables '{"id":<[newrelic] account_id>,"q":"<NRQL>"}'` (the JSON built with
  `serde_json`) through `runner::run` with a null stdin and `newrelic::DEADLINE` (30 s, `newrelic
  did not answer within 30s`), logged as `newrelic`; the NRQL is `model::memory::nrql` for the
  `Resource` asked (`read_usage`) and the answer is read there (both in `src/model/AGENTS.md`). `newrelic nrql query` cannot be used: its
  Go struct fails to unmarshal a `FACET … TIMESERIES` answer and every real read exited with
  that error (phase 106). Passing the NRQL as a variable keeps it out of the GraphQL text. Not
  found on PATH reads `newrelic not found on PATH`; a failure shows the first `FATA[` or
  `level=fatal` line of stderr without its logrus prefix (for the `time=… level=fatal msg="…"`
  form logrus prints to a pipe, the `msg` value unquoted), else its last line, else `newrelic
  exited with <code>`. The orchestrator verified the command and its answer against the real
  CLI (`plans/phase-106-nerdgraph.md`). Tests use a
  `newrelic` shim (`tests/newrelic.rs`). The `memory` worker calls it through
  `worker::read_memory`, which runs nothing for a queued ask that is no longer `App::memory_latest`;
  a call already running is not stopped. The details pane's pod usage (#282) runs the same command
  with `model::usage::nrql` (`read_pod_usage`) on its own `usage` worker (`worker::read_usage`,
  `App::usage_latest`), so a chart read in flight never delays it. A card's warning (#283) runs it
  with `model::usage::replicaset_nrql` (`read_replicasets`) on its own `hot` worker
  (`worker::read_hot`).
- What each `S` action makes `CliGh` run (`merge`, `update_branch`, `change_status`, `checkout` and its remotes guard, `rerun_failed`, `log_failed`): see `src/app/AGENTS.md`.
