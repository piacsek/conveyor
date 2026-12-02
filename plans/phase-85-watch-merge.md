# Phase 85: a watched pull request merges itself once its checks pass (#165)

## Context

Issue #165, the owner's, extends the watch of #164 (`plans/phase-83-watch.md`): a watched pull
request is merged once its checks pass, and on a merge-queue base it is added back to the queue
when failing merge-group checks kick it out. Phase 85 is a multiple of 5, so it opens with the
sweep of phases 83 to 84; phase 84 (#162) was not on `main` when the build began, so the feature
was built first and the sweep written once it merged.

## Verified facts (2026-12-02, at `dc48e81`)

- `a` sends `StatusChange::EnableAutoMerge { node_id, method, head_oid }`
  (`enablePullRequestAutoMerge` with `expectedHeadOid`) when `viewerCanEnableAutoMerge`; `m`
  sends `Request::Merge` (`gh pr merge --match-head-commit`) or, on a merge-queue base,
  `StatusChange::Enqueue` (`enqueuePullRequest`, `expectedHeadOid`). Both set `merge_landing`
  on success or a timeout. `m` judges only drafts and queued pull requests; GitHub refuses the
  rest.
- `RemovedFromMergeQueueEvent.reason` reads lower case. Read on `github/docs` (public, has a
  queue) with `gh api graphql`: `timelineItems(last: 4, itemTypes: [ADDED_TO_MERGE_QUEUE_EVENT,
  REMOVED_FROM_MERGE_QUEUE_EVENT])` on merged pull requests shows `Added`, `Removed:
  failed_checks`, `Added`, `Removed: merged`, minutes apart. Phase 81 saw `failed_checks`,
  `merged`, `manual`, `merge_conflict`, `checks_timed_out`, `stack_invalidated`, and `null`.
  `model::health::event` already sorts them: `failed_checks` is a kick, `merged` is no removal
  of its own, any other reason is "removed otherwise".
- The kick signal costs no extra call: `timelineItems(last: 1, itemTypes:
  [ADDED_TO_MERGE_QUEUE_EVENT, REMOVED_FROM_MERGE_QUEUE_EVENT])` added to `queries/prs.graphql`
  kept `rateLimit(dryRun: true) { cost }` at 2 for `first: 50` on `github/docs`, and five
  alternating runs of `first: 10` took 4.80 s without it and 4.92 s with it on average.
- A merge-group check runs on the merge group's commit, not the head, so a kicked pull request's
  own checks stay green in `statusCheckRollup`.
- Unverified (no merge queue to write to): which `mergeStateStatus` GitHub reports for a pull
  request ready to join a queue, and whether `autoMergeRequest` survives a kick. The watch
  re-adds after a kick whatever auto-merge reads, so the second does not matter.

## Decided

Given by the orchestrator:

1. Starting a watch (after `y`) also enables auto-merge when `viewerCanEnableAutoMerge`, the
   `StatusChange::EnableAutoMerge` `a` sends, pinned to the watched head. Where auto-merge is
   already on, nothing is sent. The confirm dialog names what will happen.
2. With no auto-merge, checks all green and the pull request mergeable, the watch sends the
   merge `m` sends (`Request::Merge`, `--match-head-commit` the watched head; on a merge-queue
   base `StatusChange::Enqueue`). A merge that went through ends the watch (`#N merged by its
   watch`).
3. A watch on a queued pull request keeps watching. When it leaves the queue unmerged because
   its merge-group checks failed (the last removal reads `failed_checks`), the watch re-adds it
   with `enqueuePullRequest` (pinned head), one retry from `prs.watch_retries`. A removal for
   any other reason ends the watch, footer only.
4. Unwatch leaves auto-merge as it is (`a` turns it off).
5. A merge or enqueue the watch sends sets `merge_landing` like `m` and `a`, goes through the
   same write machinery, and never goes out while the `S` popup or a confirm dialog is open on
   its row.
6. A merge or enqueue GitHub refuses ends the watch; the write keeps its own failure mark.
7. A review still required keeps the watch waiting; the merge path fires only on
   `mergeStateStatus` `CLEAN`, `HAS_HOOKS` or `UNSTABLE`.

Decided by the builder (smallest option, reversible by a later pull request):

- The confirm question stays `watch #N <title>?`; what will happen goes below it like the
  jump's warning, wrapped whole and never cut by a long title: `It merges once its checks pass
  and reruns failing checks up to K times.` (`… reruns failing checks once.` with
  `prs.watch_retries = 1`, `… pass; failing checks are not rerun.` with 0).
- `w` is offered on a queued pull request now: watching one already in the queue is how it gets
  re-added after a kick.
- The kick is read from the pull request query itself (`timelineItems(last: 1)` of the add and
  removal events), so it costs no call; `PullRequest::queue_event` is the last of them, parsed by
  `model::health::event`.
- Review round 1, no clock comparison: conveyor's clock is never compared with GitHub's
  `createdAt`, since skew made a fresh kick look old (re-added without a retry, forever). Every
  enqueue on a pull request whose last queue event is a kick or a removal spends a retry, so
  the free enqueue is only for one never queued. A kick is re-added whatever `autoMergeRequest`
  reads; a re-add that timed out and did not happen is sent again for another retry. A removal
  for another reason ends the watch unless it is the very event the watch saw at its start
  (`Watch::seen`, compared as GitHub gave it): that one is re-added for a retry, since watching
  asked for a merge. A last event that is an add reads as still queued, so a pull request
  GitHub put back itself (`stack_invalidated`) is not ended for it in between.
- A kick, or the start's removal, with no retry left ends the watch with a mark: `! watch
  failed: kicked from the merge queue, no retries left` (`it left the merge queue, no retries
  left`), also with `prs.watch_retries = 0`.
- Review round 1: no auto-merge is enabled at the start on a pull request that can merge now
  (`CLEAN`, `HAS_HOOKS`, `UNSTABLE`, as gh's `isImmediatelyMergeable`): GitHub refuses it with
  `Pull request is in clean status`, so the watch merges it instead. Should that refusal still
  come (the state moved between the card and the call), the watch goes on and settles.
- Review round 1: unwatch acts on the row's key alone, so the watch's own enable changing the
  `a` offer under the popup does not refuse it as changed.
- The watch waits while its row is in `merge_landing`. A write the watch sent on a tab not on
  screen also waits for a fetch of the watch's own tab, so a result fetched before the answer
  never sends the same write twice.
- Enabling auto-merge at the start is a write of the watch: refused, it ends the watch with the
  write's own mark (`! enable auto-merge failed: …`), except for a clean status; timed out, the
  watch goes on.
- After the watch's own merge went through, the footer reads `#N merged by its watch` and the
  watch ends at once; a merge that reached the queue or GitHub's auto-merge ends it on the
  refresh that reads `MERGED` (`stopped watching #N: it was merged`), as in #164.
- The footer after a refused write: `stopped watching #N: its merge failed`, `… it could not be
  added to the merge queue`, `… auto-merge could not be enabled`.
- Screenshots: nothing new on the main interface; `scripts/screenshots.sh` shoots the merge
  confirm, not the watch's, so no image changes. The demo pull requests have no
  `viewerCanEnableAutoMerge`, so the watch in the `details` shot sends nothing.

## Design

- `src/sources/queries/prs.graphql` gains the `timelineItems(last: 1)` above;
  `model::prs::PullRequest::queue_event: Option<health::Event>`.
- `WatchTarget` gains `auto_merge: Option<StatusChange>`, the enable to send at `y`, built in
  `watch_offer` with the repository's merge method, so `reconfirm` refuses a change of it.
- `Watch` swaps `rerun: Option<Vec<u64>>` for `sent: Option<WriteKind>`, the write it is waiting
  on, and gains `seen`, the last queue event at its start. `verdict` gains `Merge` (merge or
  enqueue by base, `requeue` when it spends a retry).
- `receive_merged` and `receive_status` call `watched_write_landed` after their notice, as
  `receive_rerun` calls `watched_rerun_landed`.
- `ui::dialog::warning` takes the retries and says what the watch will do.

### States

Every state of `plans/phase-83-watch.md` this changes, and each new one. The others hold as
written there.

| External state on a result of the watch's tab | What conveyor does | Card and footer |
| --- | --- | --- |
| `y` on the watch, `viewerCanEnableAutoMerge`, not `CLEAN`/`HAS_HOOKS`/`UNSTABLE` | enables auto-merge pinned to the watched head, and watches | eye; spinner and `enabling auto-merge…`; footer `watching #N` |
| `y` on the watch, auto-merge already on, not allowed, or the pull request can merge now | watches; nothing sent | eye; footer `watching #N` |
| Enabling auto-merge at the start refused with `Pull request is in clean status` | keeps watching; the next result settles it | the write's own mark |
| Enabling auto-merge at the start refused otherwise | ends | its own mark `! enable auto-merge failed: …`; footer `stopped watching #N: auto-merge could not be enabled` |
| Enabling auto-merge at the start timed out | keeps watching | `! auto-merge may be on` (the write's own) |
| All green (or no checks), auto-merge on | waits; GitHub merges or queues it | eye; `✓` |
| All green, no auto-merge, `CLEAN`/`HAS_HOOKS`/`UNSTABLE`, no merge queue | sends the merge, `--match-head-commit` the watched head | spinner and `merging…`; footer `merging #N…` |
| The same on a merge-queue base, never queued (no queue event) | sends `enqueuePullRequest` pinned to the watched head; no retry spent | spinner and `adding to the merge queue…` |
| All green, no auto-merge, any other merge state (`BLOCKED`: a review still required; `BEHIND`; `UNKNOWN`) | waits | eye; `✓` |
| The watch's merge went through | ends | footer `#N merged by its watch` |
| The watch's merge refused | ends | its own mark `! merge failed: …`; footer `stopped watching #N: its merge failed` |
| The watch's enqueue refused | ends | its own mark `! add to the merge queue failed: …`; footer `stopped watching #N: it could not be added to the merge queue` |
| The watch's merge or enqueue timed out | keeps watching; a re-add that did not happen is sent again on a later result, one more retry | `! may be merged` / `! may be in the queue` (the write's own) |
| The watch's merge, enqueue or enable answered, until a fetch of its tab that started after it has landed | waits | eye |
| In the merge queue (was: ends with `it joined the merge queue`) | keeps watching | eye |
| Not queued, the last queue event a removal `failed_checks` (any time, before the watch too), checks green, mergeable, budget left, auto-merge on or off | re-adds it with `enqueuePullRequest` pinned to the watched head, one retry | spinner and `adding to the merge queue…` |
| Kicked, not mergeable (a review dismissed) | waits | eye |
| Kicked, budget used up, or `watch_retries = 0` | ends | `! watch failed: kicked from the merge queue, no retries left`; footer the same reason |
| Not queued, the last queue event a removal for any other reason (`manual`, `merge_conflict`, `checks_timed_out`, `stack_invalidated`, none) that is not the one seen at the start | ends | footer `stopped watching #N: it left the merge queue` |
| Not queued, the last queue event the removal seen at the start, mergeable, budget left | re-adds it, one retry | spinner and `adding to the merge queue…` |
| The same, budget used up | ends | `! watch failed: it left the merge queue, no retries left` |
| The last queue event is an add, or a removal reading `merged`, while not queued | waits | eye |
| `w` on a queued pull request (was: dim, `#N is in the merge queue`) | offered | `w  watch` |
| `w` (unwatch), also after the watch's enable changed the `a` offer | ends; auto-merge stays as it is | footer `stopped watching #N` |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| The last add or removal of the merge queue, on every pull request of the My PRs query | no event: never queued, the merge path applies | judged on each result; never compared with conveyor's clock | the same query, no extra call |
| `enablePullRequestAutoMerge`, `gh pr merge`, `enqueuePullRequest` | a refusal ends the watch with the write's mark | pinned to the watched head, so a push in between is refused | the status and merge workers, as `a` and `m` |

## Tasks

1. The plan, the metrics backfill and this phase's rows.
2. The last queue event on the pull request.
3. Starting a watch enables auto-merge; the confirm says what the watch will do.
4. The merge path and the answers to the watch's writes.
5. The merge queue: keep watching, re-add after a kick, end on any other removal; `w` on a
   queued pull request.
6. `src/app/AGENTS.md`, `src/ui/AGENTS.md`, `src/sources/AGENTS.md`, the fragment.
7. The sweep of phases 83 to 84, once phase 84 is on `main`.

## Outcome

### Sweep

Phases 83 to 84: written once phase 84 is on `main`.

## Hurdles

- none recorded
