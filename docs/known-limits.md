# Known limits

Accepted limits, one line each, with where they are written down. The orchestrator reads this
file and treats them as decided when it rates review findings, and so does the `adversarial-review`
skill. The `/code-review` agent does not read it (the root `CLAUDE.md` only points here), so
filtering its findings against this list is the orchestrator's job. Pointing reviewers here is not
priming, since the list is in the repo. A limit joins it when a review finding is declined for good; a reviewer may
still report one as must when it shows new impact.

- **The footer shows only the latest notice**: a success that lands under a prompt is hidden by
  it; a failure stays on its card (`src/app/AGENTS.md`, "A failed write marks the card";
  `plans/phase-39-failed-write-marks.md`).
- **A checkout can hang on ssh**: a key that needs a passphrase and has no agent prompts on
  `/dev/tty`, and a stalled fetch has no deadline: the checkout is the one `gh` call without
  one (`src/app/AGENTS.md`, the checkout; `src/sources/AGENTS.md`).
- **A hung `gh` or `kubectl` outlives a closed terminal**: a call with a deadline runs in its own
  process group, so the terminal's hangup does not reach it and it runs until it exits by itself
  (`src/sources/AGENTS.md`, "A call in a process group of its own outlives a closed terminal").
- **Some commits cost a call on every refresh**: a sha the batch answers `null` for and REST
  answers 422, and an upper-case sha (`src/sources/AGENTS.md`, `Pulls`).
- **The `version` check judges "feeds the binary" by path only**, can be pointed by cargo at
  manifests outside its copy, and refuses a fragment name git would quote
  (`.github/AGENTS.md`, `version.yml`).
- **`check` builds and tests on Linux only**: the tests never run on macOS, and a macOS-only
  break of the release build itself fails in the release run; the flake's macOS leg catches a
  plain macOS build break (`.github/AGENTS.md`).
- **A reused pid can hold up the gates lock**: a dead holder's pid reused by an unrelated
  `gates.sh` or `ship.sh` run makes a waiter wait for it, up to `CONVEYOR_GATES_WAIT`
  (`scripts/AGENTS.md`, the gates lock).
- **A Ctrl-C or Ctrl-\ while k9s has the terminal also fails a checkout in flight**: the
  checkout has no process group of its own, so the signal reaches it (`src/app/AGENTS.md`, `k`;
  `plans/phase-78-k9s.md`).
- **After the first `k`, SIGINT and SIGQUIT take their default action** even when conveyor was
  started with them ignored (`src/app/AGENTS.md`, `k`; `plans/phase-78-k9s.md`).
- **No tag ruleset guards `v*` tags**: the owner can still push or delete one by hand
  (`.github/AGENTS.md`).
- **A Nix outage blocks merges that touch the flake's inputs while the ruleset requires
  `flake-ok`**: a Nix, nixpkgs or `cache.nixos.org` outage then holds them until the ruleset is
  disabled; requiring it is the owner's step by hand (`.github/AGENTS.md`, the flake build, has
  the command that shows whether it is required).
- **Merge queue health keeps a pull request's last 100 events**: one with more queue, merge,
  commit and force-push events than that is counted from its last 100, and a kick whose add fell
  out of them is not counted (`src/sources/AGENTS.md`, "Merge queue health").
- **Merge queue health reads at most 1,000 pull requests a minute**: a window still over the
  search cap once split down to a minute is read to 1,000 (`src/sources/AGENTS.md`, "Merge queue
  health").
- **Merge queue health can miss a pull request updated while it reads**: one that moves from a
  window not read yet to one already read is not counted (`src/sources/AGENTS.md`, "Merge queue
  health").
- **Merge queue health still takes minutes for a busy queue's year**: four calls run at once,
  so a year of about 170 calls takes about 5 minutes instead of 10 to 15, and the pages of one
  window stay one after another (a cursor); each call costs 1 point, so a year spends about 170
  of the 5,000 an hour that the other columns share (`src/sources/AGENTS.md`, "Merge queue
  health"; `plans/phase-84-health-parallel.md`).
- **Merge queue health gives up after four waits for the rate limit in one reading** (each the
  ladder's next step of 1, 2, 4 and 5 minutes, carried from the reading before until a page sent
  after a wait answers or the limit ended more than 5 minutes ago, so 20 minutes at most plus what was left of a limit, one call in flight
  from the first): a primary limit spent for most of an hour fails the reading, and `r` reads it
  again after the limit's next wait (`src/sources/AGENTS.md`, "Merge queue health";
  `plans/phase-84-health-parallel.md`).
- **A health reading left running is dropped by any newer reading asked for**: another
  repository, period or day, and it starts again from zero when it is shown again
  (`src/app/AGENTS.md`, `H`; `plans/phase-82-longer-health.md`, decision 13).
- **Merge queue health buckets by the offset conveyor started with**: a DST change during a
  session shifts them by an hour until a restart (`src/model/AGENTS.md`, "Merge queue health";
  `plans/phase-81-queue-health.md`, decision 15).
- **A repository that turns its merge queue off mid-period reads every later merge as skipping
  it**: the reading cannot see when a queue rule was removed, so the cutoff is only the first
  add the reading saw per base (the #211 entry of `plans/unphased.md`).
- **The Insights section can come and go**: it follows the selected bar, so moving with `h`/`l`
  shows and hides it and the chart's height shifts, and a popup too short for it shows no
  unchanged count at all, since the chart keeps priority (`plans/phase-89-health-insights.md`).
- **A rollout's counts can read `rolling out 4/4`**, while old pods drain, pods sit inside
  `minReadySeconds` or the generation is unobserved, and a Deployment paused mid-rollout shows
  its sha's marker with no paused hint: the marker is updated over desired, kept short on
  purpose (`plans/phase-92-rollout-progress.md`). A rollout of a broken image reads
  `rolling out 1/2` while its first new pod crash-loops, until `progressDeadlineSeconds` passes
  and it reads stalled (#188).
- **A done reason can be wrong in both directions**: with its pods not read, a steady
  Deployment with every pod unready reads `rolling out D/D` beside its red health; a scale-up
  from zero reads `rolling out 0/D` until its first pod is listed; and after a Recreate rollback
  Kubernetes keeps a `NewReplicaSetAvailable` naming the ReplicaSet it left, so an unready pod
  reads `rolling out` until the next rollout (the #188 entry of `plans/unphased.md`).
- **On a terminal that does not answer the cursor query, keys typed while k9s starts land on the
  shell screen**: they are echoed there and stay in its scrollback, since conveyor leaves the
  alternate screen before k9s so that k9s's switch saves the shell's cursor (`src/app/AGENTS.md`,
  `k`; the #181 entry of `plans/unphased.md`).
- **A watch does not wait out requirements GitHub hides behind `BEHIND`**: on a merge-queue base
  it enqueues a `BEHIND` pull request whose review is `APPROVED` or empty and, when GitHub refuses, ends naming GitHub's
  reason (`src/app/AGENTS.md`, "A watch merges"; `plans/unphased.md`, #172).
- **A watch that updated a behind branch adopts the next new head it sees**, even one someone
  else pushed or a `u` by hand made, until the first result on the old head a minute or more
  after its update answered, so on a long `refresh_secs`, a hidden tab or a failed refresh the
  window lasts a refresh interval or longer; telling them apart needs the head's parents, and
  ending the window by time alone would end a watch whose own update GitHub showed late
  (`src/app/AGENTS.md`, "A watch merges"; `plans/unphased.md`, #216 and #242).
- **An update GitHub shows more than a minute after its answer costs a watch a retry**: the old
  head still reads `BEHIND`, so the watch sends the update again, which answers
  `already up-to-date`, and with no retry left it ends with `behind its base; no retries left`
  though the update landed (`plans/unphased.md`, #242).
- **A watch merges its updated branch before CI that queues late**: on a base that does not
  require checks, a check run queued more than a minute after the watch first saw the updated
  head (two minutes while the head shows no check at all) is not waited for, since nothing on the pull
  request says a check is still to come (`src/app/AGENTS.md`, "A watch merges";
  `plans/unphased.md`, #242).
- **A watch's branch update is not pinned to a head**: `gh pr update-branch` takes none, so a
  commit pushed in the seconds between the watch's decision and its update is merged with the
  base, and the watch then follows that head (`plans/unphased.md`, #216).
- **Merge queue health trusts the months it kept on disk**: a pull request deleted, or a
  repository transferred, after its month was written still counts there until `R`; a month
  written 7 days after it ended keeps an open pull request's unended add or unfollowed kick as
  it was, so a closed period read from disk misses what followed; at a negative
  UTC offset last year still asks GitHub, until 2 February, for the pull requests created before
  its end and updated since 1 January UTC
  (`src/sources/AGENTS.md`, "Merge queue health keeps ended UTC months on disk";
  `plans/phase-94-health-cache.md`).
- **A month of merge queue health can be written short**: GitHub search pages by offset, so a pull
  request leaving an older window while it is paged can make the next page skip one that did not
  move, and its month is written without it until `R`; catching it needs re-reading every window
  (`plans/phase-94-health-cache.md`, review round 2).
- **A Deployed build too far behind reads `○`**: the walk that counts it stops after 10 pages,
  1,000 commits of every branch since the oldest loaded build, and a first-parent commit
  committed before the deployed one ends it as off the branch (`src/sources/AGENTS.md`,
  Deployed; #229).
- **A Deployed build that main reached outside its first-parent line reads `○`**: a foxtrot merge
  (a direct push making the deployed commit a second parent) or committer clocks out of step
  ends the first-parent walk as off the branch; a pull request landed through GitHub reaches
  neither (`src/sources/AGENTS.md`, Deployed; #229).
- **The Teleport login hint names only the kube cluster**: with several Teleport proxies or a
  leaf cluster, the `tsh kube login <name>` it shows runs against the current `tsh` profile, since
  carrying `--proxy` and `--teleport-cluster` would make the command too long for a card (#203);
  `l` passes both (`plans/phase-103-tsh-login.md`).
- **A Deployed fetch already reading when `l` starts is not held**: if tsh switches kubectl's
  current-context before that fetch's calls end, an environment with an empty `context` can show
  the other cluster's deployment for one refresh, until the refresh after the login, and on an
  expired session its kubectl calls, already running, can have opened a browser login of their
  own beside tsh's; waiting for the fetch would hold the key up to the 15 s deadline (`src/sources/AGENTS.md`, "A logged-out
  row on a Teleport context says how", the hold; #271).
- **`l` leaves tsh on the row's proxy**: when a row's exec names a `--proxy` other than the
  current `tsh` profile's, the login makes that proxy the active profile, and conveyor puts back
  only kubectl's current-context, since restoring the profile would take a second interactive
  login (`plans/phase-103-tsh-login.md`, review round 3; #271).
- **My PRs pages of more than about 35 pull requests time out on busy repositories**: GitHub
  answers the search `HTTP 504` past about 35 a page where pull requests carry many checks (20
  took 4 s, 40 hit the 10 s server timeout), so keep `limit` near its default and let the list
  page (`src/sources/AGENTS.md`, My PRs; #259).
- **A row can drop out of My PRs for one refresh**: pages are read one after another by cursor,
  so a pull request closing between two page reads shifts the next page past one row until the
  next refresh; a watch on a tab of several pages waits for two results without its row before
  it reads its state (`src/app/AGENTS.md`, the watch; #259).
- **A watch on a pull request that left its tab loads that tab's pages once, and they stay
  loaded for the session**: an `OPEN` read walks the pages to find its row, and the pages it
  asked for are not handed back once the watch ends (`src/app/AGENTS.md`, the watch; #259).
- **Beside a zoomed column, the details and the `L` log are narrower**: they take
  `details_percent` of the width, and lines do not wrap, so long log lines are cut sooner than
  in the stacked layout; `z` gives the wide log back (`src/app/AGENTS.md`, Zoom;
  `plans/phase-102-zoom-side-details.md`).
- **The memory chart reads the container named like the `deployment`**: the query filters
  `containerName` on the environment's `deployment`, so a Deployment whose container is named
  otherwise, or a container without a memory limit, reads `no samples in the last hour for
  container <deployment> in <namespace>`; a `newrelic_container` key can come when one is needed
  (`plans/phase-105-memory-chart.md`; #275).
- **A memory read already running for a closed popup holds the worker**: only queued stale asks
  are skipped, so a fresh popup can wait up to the 30 s deadline behind a `newrelic` call that was
  running when the last one closed (`plans/phase-105-memory-chart.md`; #275).
