# Phase 99: watching a pull request no longer ends early, waits forever or misreports (#198)

## Context

Issue #198, the owner's, folds #170, #201 and #202 into one phase. Four gaps in `w` (watch), all
in `src/app/actions/watch.rs` and the check mapping in `src/model/prs.rs`:

1. A behind pull request on a merge-queue base: a failed enqueue that is not GitHub's refusal
   (offline, a crash, signed out) shows the raw error, and a re-add after a kick can be sent
   again on every refresh that still shows the old kick, spending the retries.
2. A failed check beside a job waiting for an environment approval holds the watch forever.
3. A watch on a hidden My PRs tab that ends as already merged leaves that tab's row open with
   `u` and `t` not held back.
4. `github_message` drops every parenthesised group, and an unclosed ` (` drops the rest.

A fix to a shipped feature: `kind: fix`.

## Verified facts (2026-12-12, at `17cf292`)

- `CliGh::change_status` runs `gh api graphql` for an enqueue, and the failure is gh's stderr.
  Captured against this repository's merged #234 (gh 2.106.1): gh prints `gh: <message>`, and
  each further error of the same answer on a line of its own, with no ` (<path>)` suffix and no
  `GraphQL: ` prefix (`tests/fixtures/enqueue-refused-no-queue.txt`). The ` (<path>)` suffix,
  joined by `, `, is the shape of gh's own commands (`gh pr …`), which the tests use too.
- This repository has no merge queue (`mergeQueue(branch: "main")` is `null`), so GitHub answers
  `Merge queues are not enabled for piacsek/conveyor.` before it looks at the merged state:
  the answer for an already merged pull request cannot be captured here.
- `Failure::said_by_gh` sorts gh's stderr into `RateLimited`, `NotSignedIn`, `Offline` or
  `Other`; a panic is `Crashed`, a deadline `TimedOut`, a missing `gh` `ProgramMissing`. Only
  `Other` is GitHub (or gh) refusing.
- `check_run_conclusion` maps `WAITING` and `REQUESTED` to `CheckConclusion::Pending`, and a
  check's `run_finished` is its suite's conclusion, which stays `null` while any job of the run
  waits.
- `land` records the tab on screen; the watch's already-merged branch returns before the arm
  that records the watch's own tab.

## Decided

Given by the issue and the orchestrator:

- A behind pull request's refused enqueue ends the watch with `it could not be added to the
  merge queue: <GitHub's words>`, the first line only, and only for a refusal (`Other`); any
  other failure ends it with the generic `it could not be added to the merge queue`. A refused
  enqueue of a `CLEAN` pull request keeps the generic line.
- A re-add that lands moves the watch's `seen` past the kick it answered.
- A check waiting for an approval does not count as running.
- The already-merged branch records the watch's tab too.
- `github_message` strips only a ` (<identifier>)` suffix per error.
- Section 4's fixture: this repository cannot produce the merged answer (no merge queue), so
  the "Pull request is already merged" assumption stays.

Decided by the builder (the smallest option each time):

- GitHub's words are the first line with gh's leading `gh: ` and a trailing ` (<identifier>)`
  dropped; a `GraphQL: ` prefix is kept, since gh's `api` command never writes it.
- An identifier is letters, digits, `_` and `.` (a GraphQL path such as `enqueuePullRequest` or
  `repository.pullRequest`), followed by the end of the line or a `,`.
- After an enqueue that landed (or was refused as already queued), up to two refreshes with no
  new queue event wait instead of resending: the same stale refresh resent the first enqueue
  too. The third resends, spending a retry, so an entry that never shows up, or leaves without a
  removal event, cannot hold the watch forever (review round 1). Two, not one: the first
  refresh after the answer is often still stale, the `FOLLOW_UP` one after it usually not. A
  resend after a timeout still happens at once, since a timed-out write did not land.
- `WAITING` is the approval state. The issue named `REQUESTED` too, but review round 1 found it
  is a check run about to start (a matrix leg or a dependent job being created), so it still
  reads as running. A `WAITING` check run carries `Check::awaiting_approval`; a run whose suite has no conclusion and whose
  unfinished check runs all await an approval carries `Check::run_awaits_approval` on each of
  its checks.
- A failed check whose run awaits an approval cannot be rerun (GitHub reruns only a finished
  run). When nothing else can be rerun the watch keeps waiting, and ends with the mark `a failed
  run waits for an approval` once the run has been held for 30 minutes (`HELD_FOR`, no config
  key), instead of waiting for an approval nobody gives. Review round 2: `WAITING` is also an
  environment's wait timer or a protection rule an app clears, which end on their own, so
  ending at once stopped watches that would have finished. A time bound, since the watch has
  `App::now`; the wait starts again whenever a refresh does not show the run held.
- With no failure, a check awaiting an approval still holds the merge: the card's overall
  state stays pending, and merging around a deployment someone may still approve is not the
  watch's call.
- `docs/known-limits.md`: the `BEHIND` bullet says `APPROVED` or empty.

## States

Once the pull request is open, at the watched head, not a draft, without conflicts or requested
changes. Tests in `tests/watch/` unless named.

| State | Before | Now | Test |
| --- | --- | --- | --- |
| Behind on a merge-queue base, enqueue refused by GitHub (`Other`) | `stopped watching #N: <raw error, every line>` | `stopped watching #N: it could not be added to the merge queue: <first line, without gh: and the (<path>) suffix>` | `refused.rs`: `a_refused_enqueue_of_a_behind_pull_request_says_so_before_github_s_words`, `a_refusal_of_several_lines_shows_only_its_first`, `the_captured_refusal_reads_without_gh_s_prefix`; `queue.rs`: `a_refused_enqueue_of_a_behind_pull_request_ends_the_watch_with_github_s_reason` (updated) |
| Behind on a merge-queue base, enqueue failed offline, signed out or crashed | `stopped watching #N: <raw error>` | `stopped watching #N: it could not be added to the merge queue` | `refused.rs`: `an_enqueue_of_a_behind_pull_request_that_failed_offline_keeps_the_generic_line`, `…_crashed_…`, `…_signed_out_…` |
| `CLEAN` on a merge-queue base, enqueue refused | generic line (unchanged) | the same | `refused.rs`: `a_refused_enqueue_of_a_clean_pull_request_keeps_the_generic_line` |
| Kicked, re-added, the re-add answered OK, a refresh still shows the old kick | re-adds again, spends a retry each time | waits; `seen` is the kick | `queue.rs`: `a_refresh_still_showing_the_kick_after_the_re_add_landed_waits` |
| Enqueued, answered OK, a refresh shows it neither queued nor with a new event | re-sends, spends a retry | waits | `queue.rs`: `a_refresh_not_showing_a_landed_enqueue_yet_waits` |
| The same on a third refresh in a row | re-sends | re-sends, spends a retry | `queue.rs`: `a_landed_enqueue_still_not_shown_after_two_refreshes_is_sent_again` |
| Kicked, re-add timed out, the refresh shows the same kick | re-adds, spends a retry (unchanged) | the same | `queue.rs` (unchanged) |
| Kicked again after a landed re-add (a new event) | re-adds | the same | `queue.rs`: `a_new_kick_after_a_landed_re_add_is_added_back` |
| A failed check in a finished run, another run's job awaits an approval | waits forever | reruns the failed run | `approval.rs`: `a_failed_run_beside_a_job_awaiting_an_approval_is_rerun` |
| A failed check whose own run is held open only by a job awaiting an approval, nothing else to rerun | waits forever | waits | `approval.rs`: `a_failed_run_held_open_by_an_approval_keeps_waiting_at_first`, `a_failed_run_held_open_for_29_minutes_still_waits` |
| The same, held for 30 minutes | waits forever | ends; mark `! watch failed: a failed run waits for an approval` | `approval.rs`: `a_failed_run_held_open_for_30_minutes_ends_the_watch_with_a_mark` |
| Held, then a refresh not showing it held, then held again | waits forever | the 30 minutes start again | `approval.rs`: `a_held_run_that_was_let_go_starts_its_wait_again` |
| The same, another failed run can be rerun | waits forever | reruns that run | `approval.rs`: `a_held_run_leaves_another_failed_run_to_be_rerun` |
| A failed check whose run still has a job running beside the waiting one | waits | waits (unchanged) | `approval.rs`: `a_failed_run_with_a_job_still_running_beside_the_approval_waits` |
| No failure, a check awaits an approval | waits | waits (unchanged) | `approval.rs`: `a_green_pull_request_with_a_job_awaiting_an_approval_waits` |
| `WAITING` check run | pending | pending, awaiting an approval; its held run carries it | `parse_prs.rs`: `a_waiting_check_run_awaits_an_approval`, `a_run_held_open_only_by_a_waiting_job_awaits_an_approval`, `a_run_with_a_job_still_running_does_not_await_an_approval` |
| `REQUESTED` check run (about to start) | pending | pending, running; its run is not held | `parse_prs.rs`: `a_requested_check_run_does_not_await_an_approval`, `a_run_with_a_requested_job_beside_a_failure_does_not_await_an_approval` |
| Merge or enqueue refused as already merged, watch on a hidden tab | lands the active tab only | lands the active tab and the watch's tab | `tabs.rs`: `an_already_merged_answer_on_a_hidden_tab_holds_u_back_there` |
| Refusal whose words hold ` (text)` that is not a path | the group is dropped | kept, so `already … queue` inside it reads as queued | `refused.rs`: `a_refusal_naming_the_queue_in_parentheses_reads_as_already_queued` |
| Refusal with an unclosed ` (` | the rest is dropped | kept | `refused.rs`: `an_unclosed_parenthesis_keeps_the_rest_of_the_refusal` |
| Several errors, each with ` (<path>)` | stripped (unchanged) | the same | `queue.rs` (unchanged) |

## Text in narrow places

The footer is one line cut at the terminal's width, as before; the new card mark is cut like any
mark.

| Text | 40-column card or 80-column footer | CJK title |
| --- | --- | --- |
| `! watch failed: a failed run waits for an approval` | cut with `…` after `a failed run wa` on a 40-column card, like every mark | the mark has no title |
| `stopped watching #N: it could not be added to the merge queue: <words>` | the words are cut first, the reason stays whole on 80 columns | the footer has no title |

## Outcome

- `watched_write_landed` ends a behind pull request's refused enqueue with `it could not be added
  to the merge queue: <words>` (`github_words`: the first line, without `gh: ` and the ` (<path>)`
  suffix) only for `FailureKind::Other`; any other kind and every `CLEAN` refusal keep the
  generic line.
- `Watch::answering` holds the queue event a merge or enqueue was sent for; an enqueue that
  lands, or is refused as already queued, moves `seen` to it and sets `Watch::landed` to
  `STALE_REFRESHES` (2); `settle` answers `Verdict::Landing` on a refresh with no news, which
  counts one down, and resends once none is left.
- Only `WAITING` awaits an approval (`awaits_approval`); `REQUESTED` reads as running.
- The already-merged branch pushes `(key, tab, false)` into `merge_landing` when the watch's tab
  is hidden, as the harmless path does.
- `without_paths` strips only a ` (<identifier>)` per error and keeps any other parentheses and
  an unclosed ` (`.
- `Check::awaiting_approval` and `Check::run_awaits_approval` come from `newest_checks`
  (`held_by_approval`); `verdict` counts neither as running and answers `Verdict::Held` when
  nothing else can be rerun. `watch_held` records `Watch::held_since` and ends with `a failed run
  waits for an approval` after `HELD_FOR` (30 minutes); any other verdict clears it.
- The refusal text helpers moved from `watch.rs` to `src/app/actions/refusal.rs`, keeping
  `watch.rs` under 700 lines.
- Section 4's fixture: this repository has no merge queue, so `enqueuePullRequest` on its merged
  #234 answers `Merge queues are not enabled for piacsek/conveyor.` and the "Pull request is
  already merged" wording stays an assumption. The capture showed the real shape of the error
  instead (`gh: <message>`, one error per line, no suffix), kept as
  `tests/fixtures/enqueue-refused-no-queue.txt` and read by
  `refused.rs::the_captured_refusal_reads_without_gh_s_prefix`.
- Tests: `tests/watch/refused.rs` and `tests/watch/approval.rs` are new; `queue.rs`, `tabs.rs`
  and `tests/parse_prs.rs` gained tests; `queued`, `left` and `enqueue` moved to
  `tests/watch/helpers.rs`. Guides: `src/app/AGENTS.md`, `src/model/AGENTS.md`,
  `docs/known-limits.md` (the `BEHIND` bullet now says `APPROVED` or empty).

## Hurdles

- `api-shape` the tests and the guide assumed gh's `GraphQL: <msg> (<path>)` error shape for the enqueue, but `gh api graphql` writes `gh: <msg>` per line; captured against this repository and pinned in a fixture → code
- `api-shape` moving `seen` alone did not stop the stale re-add: a refresh with no news resent the enqueue too, so a landed enqueue now waits for news → code
- `review-loop` round 1: `REQUESTED` (a check run about to start) was read as an approval wait, and a landed enqueue that never showed waited without a bound; only `WAITING` counts now, and two stale refreshes are the bound → code
- `review-loop` round 2: `WAITING` also covers wait timers and app-cleared protection rules, so a held run now waits 30 minutes before the watch ends → code
- `test-seam` this repository has no merge queue, so GitHub's answer for enqueueing a merged pull request could not be captured → none
