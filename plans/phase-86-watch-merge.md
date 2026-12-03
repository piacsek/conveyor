# Phase 86: a watched pull request merges itself once its checks pass (#165)

## Context

Issue #165, the owner's, extends the watch of #164 (`plans/phase-83-watch.md`): a watched pull
request is merged once its checks pass, and on a merge-queue base it is added back to the queue
when failing merge-group checks kick it out. It was built as phase 85, a sweep phase, while phase
84 (#162) was not on `main` yet; it was renumbered 86 so it could merge without waiting, and the
sweep of phases 83 to 84 goes to the next phase started after phase 84 merges.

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
- Read by the orchestrator on a live merge queue (no names kept): on a merge-queue base,
  approved and green pull requests read `mergeStateStatus` `CLEAN` or `BEHIND`; `BLOCKED`
  appeared only with `reviewDecision` `REVIEW_REQUIRED`; a queued entry read `CLEAN`.
- Unverified (no merge queue to write to): whether `autoMergeRequest` survives a kick. The
  watch re-adds after a kick whatever auto-merge reads, so it does not matter.

## Decided

#197 later took GitHub's auto-merge out of the watch: `y` enables nothing, a green and mergeable
pull request is merged or enqueued (where auto-merge is already on and the base has no merge
queue, the watch waits and GitHub merges it), merged by any route ends the watch
with `#N merged`, and on a base without a merge queue a behind pull request ends the watch with
a mark asking for an update. The items and rows below that it changed say so; its states are in
[plans/unphased.md](unphased.md) (#197).

Given by the orchestrator:

1. Starting a watch (after `y`) also enables auto-merge when `viewerCanEnableAutoMerge`, the
   `StatusChange::EnableAutoMerge` `a` sends, pinned to the watched head. Where auto-merge is
   already on, nothing is sent. The confirm dialog names what will happen. (Removed by #197:
   `y` sends nothing.)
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
- Review round 2 simplified the queue rules to three, after two rounds of musts in them:
  1. History is not news. `Watch::seen` is the last queue event on the row at `y`, whatever its
     kind; an event equal to it reads as no event. Only an event that differs from it, on a
     base whose merge queue is on, is news: a kick is re-added, any other removal ends the
     watch, an add or a removal reading `merged` waits. With no news the watch takes the
     never-queued path. Conveyor's clock is never compared with GitHub's `createdAt`.
  2. One budget. The watch's first merge or enqueue on the never-queued path is free; every
     write after it spends one retry: each rerun, each re-add after a kick, each resend after a
     timeout (it shows as no news again). No retry left ends the watch with a mark, `no retries
     left after N tries` (`after 1 try`; `retries are off (prs.watch_retries = 0)`), for reruns
     too (#164 said `still failing after N reruns` and `reruns are off`).
  3. The queue follows the base. Re-adds and enqueues go out only where
     `isMergeQueueEnabled`; elsewhere queue events are ignored and the merge path runs. On a
     queue base the watch enqueues whatever auto-merge reads (an old kick may leave auto-merge
     on and nothing queued); off a queue base auto-merge on means GitHub merges, so it waits.
  `seen` does not move after an enqueue lands: the budget alone bounds every repeat, and an
  event after the start always differs from it.
- Answers that count as success: an enqueue refused because the pull request is already in the
  queue (GitHub queued it itself, through auto-merge or a re-add), and the start's enable
  refused with `Pull request is in clean status`. The card keeps no mark, the footer says
  `#N is in the merge queue already` or `#N can merge now; its watch merges it`, and the watch
  waits for a fetch that started after it. The clean-status wording is quoted in public issues
  (`… is in clean status (enablePullRequestAutoMerge)`); the already-queued wording could not
  be found in gh's source or a public issue, so any refusal of the enqueue naming `already` and
  `queue` counts.
- No auto-merge is enabled at `y` on a pull request that can merge now (`CLEAN`, `HAS_HOOKS`,
  `UNSTABLE`, as gh's `isImmediatelyMergeable`) or is already queued. Whether to enable it is
  worked out at `y` from the row then, not carried on `WatchTarget`, so a merge state moving
  under the dialog does not refuse the `y`.
- Unwatch acts on the row's key alone, busy or not, and says `stopped watching #N` only when it
  removed a watch: one that had already ended keeps its card mark and no false footer.
- The watch waits while its row is in `merge_landing`. A write the watch sent on a tab not on
  screen also waits for a fetch of the watch's own tab, so a result fetched before the answer
  never sends the same write twice.
- (Removed by #197, with the clean-status success below.) Enabling auto-merge at the start is a
  write of the watch: refused, it ends the watch with the
  write's own mark (`! enable auto-merge failed: …`), except for a clean status; timed out, the
  watch goes on.
- After the watch's own merge went through, the footer reads `#N merged by its watch` and the
  watch ends at once; a merge that reached the queue or GitHub's auto-merge ends it on the
  refresh that reads `MERGED` (`stopped watching #N: it was merged`, `#N merged` since #197), as
  in #164.
- The footer after a refused write: `stopped watching #N: its merge failed`, `… it could not be
  added to the merge queue`, `… auto-merge could not be enabled`.
- Screenshots: nothing new on the main interface; `scripts/screenshots.sh` shoots the merge
  confirm, not the watch's, so no image changes. The demo pull requests have no
  `viewerCanEnableAutoMerge`, so the watch in the `details` shot sends nothing.

## Design

- `src/sources/queries/prs.graphql` gains the `timelineItems(last: 1)` above;
  `model::prs::PullRequest::queue_event: Option<health::Event>`.
- `Watch` swaps `rerun: Option<Vec<u64>>` for `sent: Option<WriteKind>`, the write it is waiting
  on, and gains `seen` (the last queue event at `y`) and `wrote` (the free write is used).
  `verdict` gains `Merge` (merge or enqueue by base, `paid` when it spends a retry).
- `receive_merged` and `receive_status` call `watched_write_landed` after their notice, as
  `receive_rerun` calls `watched_rerun_landed`.
- `ui::dialog::warning` takes the retries and says what the watch will do.

### States

Every state of `plans/phase-83-watch.md` this changes, and each new one. The others hold as
written there.

| External state on a result of the watch's tab | What conveyor does | Card and footer |
| --- | --- | --- |
| `y` on the watch, `viewerCanEnableAutoMerge`, not queued, not `CLEAN`/`HAS_HOOKS`/`UNSTABLE` | enables auto-merge pinned to the watched head, and watches (#197: nothing sent) | eye; spinner and `enabling auto-merge…`; footer `watching #N` |
| `y` on the watch, auto-merge already on or not allowed, the pull request queued or able to merge now | watches; nothing sent | eye; footer `watching #N` |
| The start's enable refused with `Pull request is in clean status` (gone with #197) | keeps watching; waits for a fetch after it | no mark; footer `#N can merge now; its watch merges it` |
| The start's enable refused otherwise (gone with #197) | ends | its own mark `! enable auto-merge failed: …`; footer `stopped watching #N: auto-merge could not be enabled` |
| The start's enable timed out (gone with #197) | keeps watching | `! auto-merge may be on` (the write's own) |
| Green (or no checks), no news, no queue on the base, auto-merge on | waits; GitHub merges it (unchanged by #197) | eye; `✓` |
| Green, no news, mergeable (`CLEAN`/`HAS_HOOKS`/`UNSTABLE`), no queue on the base, auto-merge off | sends the merge, `--match-head-commit` the watched head: free the first time, a retry after | spinner and `merging…`; footer `merging #N…` |
| Green, no news, mergeable, a queue on the base, not queued, auto-merge on or off | sends `enqueuePullRequest` pinned to the watched head: free the first time, a retry after | spinner and `adding to the merge queue…` |
| Green, not mergeable (`BLOCKED`: a review still required; `BEHIND`; `UNKNOWN`) | waits (#197: `BEHIND` on a base without a merge queue ends with a mark asking for an update) | eye; `✓` |
| A write is due with no retry left | ends | `! watch failed: no retries left after N tries` (`retries are off (prs.watch_retries = 0)`); footer the same reason |
| Failing checks, rerunnable, no retry left (was: `still failing after N reruns`, `reruns are off …`) | ends | the same reason as the row above |
| The watch's merge went through | ends | footer `#N merged by its watch` |
| The watch's merge refused | ends | its own mark `! merge failed: …`; footer `stopped watching #N: its merge failed` |
| The watch's enqueue refused as already queued | keeps watching; waits for a fetch after it | no mark; footer `#N is in the merge queue already` |
| The watch's enqueue refused otherwise | ends | its own mark `! add to the merge queue failed: …`; footer `stopped watching #N: it could not be added to the merge queue` |
| The watch's merge or enqueue timed out | keeps watching; if the next result shows it did not happen, sent again for a retry | `! may be merged` / `! may be in the queue` (the write's own) |
| The watch's merge, enqueue or enable answered, until a fetch of its tab that started after it has landed | waits | eye |
| In the merge queue (was: ends with `it joined the merge queue`) | keeps watching | eye |
| A queue base, not queued, news: a removal `failed_checks`, mergeable, a retry left, auto-merge on or off | re-adds it with `enqueuePullRequest` pinned to the watched head, one retry | spinner and `adding to the merge queue…` |
| The same, not mergeable (a review dismissed) | waits | eye |
| A queue base, not queued, news: a removal for any other reason (`manual`, `merge_conflict`, `checks_timed_out`, `stack_invalidated`, none) | ends | footer `stopped watching #N: it left the merge queue` |
| A queue base, not queued, news: an add, or a removal reading `merged` | waits | eye |
| The last queue event is the one on the row at `y` (any kind, any age) | no news: the never-queued rows above | as those rows |
| Queue events on a base whose queue is off | ignored: the merge rows above | as those rows |
| `w` on a queued pull request (was: dim, `#N is in the merge queue`) | offered | `w  watch` |
| `w` (unwatch) on a live watch, busy or not | ends; auto-merge stays as it is | footer `stopped watching #N` |
| `w` (unwatch) on a watch that ended while the popup was open | nothing | the end's mark stays; no `stopped watching` line |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| The last add or removal of the merge queue, on every pull request of the My PRs query | no event: never queued, the merge path applies | judged on each result; never compared with conveyor's clock | the same query, no extra call |
| `enablePullRequestAutoMerge`, `gh pr merge`, `enqueuePullRequest` | a refusal ends the watch with the write's mark, except the two harmless ones above | pinned to the watched head, so a push in between is refused | the status and merge workers, as `a` and `m` |

## Tasks

1. The plan, the metrics backfill and this phase's rows.
2. The last queue event on the pull request.
3. Starting a watch enables auto-merge; the confirm says what the watch will do.
4. The merge path and the answers to the watch's writes.
5. The merge queue: keep watching, re-add after a kick, end on any other removal; `w` on a
   queued pull request.
6. `src/app/AGENTS.md`, `src/ui/AGENTS.md`, `src/sources/AGENTS.md`, the fragment.

## Outcome

- A watch now merges: at `y` it turns auto-merge on where GitHub allows it and the pull request
  is neither queued nor able to merge now; once green and mergeable it sends `m`'s merge, or an
  enqueue where the base has a merge queue. A merge that goes through ends it with `#N merged by
  its watch`.
- On a merge-queue base a queued pull request stays watched (`w` is offered on it), and a kick by
  failing checks is re-added for one retry. The pull request query reads the last queue add or
  removal (`timelineItems(last: 1)`), at no extra call.
- Three rules after round 2: history is not news (the last queue event at `y` reads as no
  event), one budget (the first merge or enqueue is free, every later write spends a retry, the
  end reads `no retries left after N tries` for reruns too), and the queue follows the base.
- The confirm dialog says what the watch will do below the question.
- Review: three rounds, closed at the owner's three-round limit with no must left. Round 1: the
  start's enable was sent on a clean pull request (GitHub refuses it), and conveyor's clock was
  compared with GitHub's event times. Round 2: four musts in the queue rules again (a re-add on a
  base without a queue, an enable on a queued pull request, the already-queued race, history read
  as news), so the rules were redesigned rather than patched. Round 3's two shoulds are #172 (a
  pull request behind its base is never queued) and #173 (any refusal saying "already" reads as
  queued); its minors are listed in the pull request under "Not fixed here".
- Renumbered from 85 to 86 so the sweep of phases 83 to 84 waits for phase 84; the branch and the
  fragment keep the name `phase-85-watch-merge`.
- Tests: `tests/watch/merge.rs` and `tests/watch/queue.rs` (new), `tests/watch/judge.rs` and
  `tests/watch/popup.rs` (changed), three parse tests in `tests/parse_prs.rs`.

## Hurdles

- `review-loop` Rounds 1 and 2 both found musts in the watch's merge queue rules (clock skew, history read as news, a re-add on a base without a queue); round 2 replaced the arms with three rules → code
- `api-shape` GitHub refuses enabling auto-merge on a pull request in clean status, which the build did not know; gh avoids it the same way (`isImmediatelyMergeable`) → code
- `api-shape` The wording of GitHub's refusal to queue a pull request already queued could not be found in gh's source or a public issue, so the match is loose (#173) → none
- `process` The phase was started as sweep phase 85 while phase 84 was not on `main`; it was renumbered 86 so it could merge first → none
