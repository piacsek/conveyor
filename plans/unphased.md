# Releases and fixes outside a phase

Changes that shipped with no phase number and no plan file, moved from `PLAN.md` or read
from their fragment.

- v0.12.1: security fix. `b` and `p` only hand http(s) URLs to `open`/`xdg-open`. A check's
  `detailsUrl`/`targetUrl` belongs to whoever posted the check, and a `file://`, app-bundle or
  custom-scheme URL would have been launched as-is; now the footer says
  `refusing to open …` and nothing is spawned. Retro: the fix and its tests were first written
  in one edit; TDD is now spelled out in AGENTS.md as never skipped.

- v0.16.1: a pull request in a merge queue shows the git-merge-queue icon in yellow instead
  of the green open icon, and My PRs lists queued pull requests first (by queue position),
  then open ones, then drafts.
- v0.16.2: holding or mashing `r`/`R` no longer queues one reload per key repeat. Each
  fetcher drains queued refresh signals when it wakes (`refresh::wait`), so a burst costs at
  most one fetch beyond the running one. A 2 s window in `App` was tried first and dropped in
  review: `app.now` freezes while keys repeat, and skipping a column mid-fetch lost an `r`.

- Phase 36 never ran as a phase: its fix to `scripts/release.sh` for a release run GitHub left
  stuck in `queued` (draft #62) was closed unmerged because phase 37 replaces the script. The
  number stays unused; the stuck run (43098019853, v0.24.1) still exists and can be neither
  cancelled nor deleted (`.github/AGENTS.md`).

- v0.26.1 (#74, fragment `no-dead-code.md`, `kind: internal`): unused code fails the tests,
  and the unused code found was removed (`tests/dead_code.rs`).
- v0.27.0 (#69, fragment `feat-pr-num-link.md`): a pull request number on a card is a
  terminal hyperlink to the pull request, in all four columns.
- Toolchain pin (fix from #89, #102, no phase and no plan file; 2026-11-16): `rust-toolchain.toml`
  pins 1.98.1 with rustfmt and clippy, so `scripts/gates.sh` runs what `check` runs (the local
  default had been a newer stable). The `toolchain:` inputs of `ci.yml` and `release.yml` stay;
  `tests/toolchain.rs` keeps them, the file and `rust-version` equal, so a bump is one pull
  request. Decision: the `tag` job sets `RUSTUP_TOOLCHAIN: stable` and keeps the runner image's
  preinstalled stable, as before; without it rustup would download 1.98.1 there first, a new
  network step in the job that pushes the tag, and the merge of this pull request starts a
  release run. `version` was already immune (its cargo runs from a scratch directory with
  `RUSTUP_TOOLCHAIN` set); `build` installs rustfmt and clippy in its toolchain step, so cargo downloads nothing there
  (`tests/toolchain.rs` keeps that step's `components:` equal to the file's).
  Fragment `kind: internal`.
- Changelog on `main` (closes #118, fragment `changelog-heading-only.md`, `kind: internal`):
  `CHANGELOG.md` on `main` holds only its `# Changelog` heading instead of a copy frozen at
  v0.24.1. Each release commit still writes the full file from the last tag's, so the binary's
  `c` pane is unchanged in a release; a working-tree build shows the heading alone.
  `tests/changelog.rs` pins the heading on `main` and checks every tag's entry in the newest
  tag's `CHANGELOG.md`.
  The `version` check no longer accepts the trim: with `main` at the heading, any change to
  `CHANGELOG.md` is refused again. `every_released_tag_keeps_its_entry` reads only `vX.Y.Z`
  tags, so a stray tag such as `v0.42.0-rc1` cannot turn `check` red.
- Rolling out once a rollout is done (#188, fragment `fix-188-rollout-steady.md`, `kind: fix`):
  a Deployment is done when its generation is observed, its `Progressing` reason is
  `NewReplicaSetAvailable`, no old-ReplicaSet pod is left (`replicas == updated`) and some pod is
  available (`available > 0`); a done Deployment is never rolling out. The
  crash-loop excuse matches the template sha only when there is one. The states, with `U`
  updated, `D` desired, `R` `status.replicas` and `A` available:

  | State | What the Deployment says | The card | Test in `tests/parse_deployed.rs` |
  | --- | --- | --- | --- |
  | Steady | done, `A == U` | its marker, `↓N · age` | `a_deployment_caught_up_with_its_spec_is_not_rolling_out` |
  | Scale-up | done, `A < U` | its marker | `a_scale_up_is_not_rolling_out` |
  | Unready pod, no restart | done, `A < U`, no pod stuck | its marker, no icon | `a_steady_deployment_with_an_unready_pod_is_not_rolling_out` |
  | Crash loop, pods read | done, `A < U` | its marker, `⚠` | `a_steady_crash_loop_whose_pods_were_read_is_not_rolling_out`; in flight `a_crash_loop_at_the_current_template_is_not_rolling_out` |
  | Crash loop, pods not read | done, `A < U` | its marker, grey `?`, `pods not read` | `a_steady_crash_loop_whose_pods_were_not_read_is_not_rolling_out` |
  | Rollout in flight | `ReplicaSetUpdated` | `◐ rolling out U/D` | `a_deployment_with_fewer_updated_replicas_than_desired_is_rolling_out` |
  | Rollback to an existing ReplicaSet | stale `NewReplicaSetAvailable`, `U == 0`, `R == D` | `◐ rolling out 0/D` | `a_rollback_to_an_existing_replica_set_is_rolling_out` |
  | Recreate mid-way | stale `NewReplicaSetAvailable`, `R == U == 0` | `◐ rolling out 0/D` | `a_recreate_with_no_pod_left_is_rolling_out` |
  | Recreate back to an existing ReplicaSet, its pods up, none available | stale `NewReplicaSetAvailable`, `R == U == D`, `A == 0` | `◐ rolling out D/D` | `a_recreate_back_to_an_existing_replica_set_with_nothing_available_is_rolling_out` |
  | Steady, every pod unready, pods read | done, its pods of the named ReplicaSet (#229) | its marker beside the red `‼ 0 of D available` (was `◐ rolling out D/D`) | `a_scale_up_from_zero_is_not_rolling_out` |
  | Steady, every pod unready, pods not read | done but for `A == 0` | `◐ rolling out D/D` beside the red `‼`; accepted, the health says it | none |
  | Crash loop of an older template, image without a sha | in flight, `A < U` | `◐ rolling out U/D` | `a_template_without_a_sha_never_excuses_a_crash_loop_without_one` |
  | Paused | `spec.paused` or `DeploymentPaused` | its marker | `a_paused_deployment_is_not_rolling_out` |
  | Stalled | `ProgressDeadlineExceeded` | its marker, `⚠ rollout stalled` | `a_stalled_rollout_is_not_rolling_out` |
  | Generation unobserved | `observedGeneration < generation` | `◐ rolling out U/D` | `a_deployment_whose_generation_is_not_yet_observed_is_rolling_out` |
  | Recreate rollback with one pod available (#192, #229) | stale `NewReplicaSetAvailable` naming the ReplicaSet rolled back from; every live pod of another | `◐ rolling out D/D` (was: its marker) | `a_recreate_rollback_with_one_pod_available_is_rolling_out` |
  | Scale-up from zero (#192, #229) | `NewReplicaSetAvailable` naming the ReplicaSet its new pods belong to, `A == 0` | its marker, `↓N · age` (was `◐ rolling out 0/D`, then `D/D`) | `a_scale_up_from_zero_is_not_rolling_out` |
  | Scale-up from zero before its first pod is listed | no live pod, `A == 0` | `◐ rolling out 0/D` for that moment | none |
  | After a Recreate rollback ended, a pod unready | the reason still names the ReplicaSet rolled back from | `◐ rolling out U/D` until the next rollout (`docs/known-limits.md`) | none |
  | Broken image, first new pod crash-looping | in flight, `U < D` | `◐ rolling out U/D` until the progress deadline (`docs/known-limits.md`) | none |

  Why: the controller sets `NewReplicaSetAvailable` when a rollout completes and keeps it through
  scale-ups and pods turning unready, so those read done, pods read or not. A rollback to an
  existing ReplicaSet can keep that reason stale for its whole rollout; the counts
  (`replicas == updated`, `available > 0`) still show it while old pods remain or nothing is
  available. From #229 the reason counts only when a live pod belongs to the ReplicaSet its
  message names (`ReplicaSet "<name>" has successfully progressed.`, the pod's `ownerReferences`);
  with no live pod naming a ReplicaSet (pods not read, none left) `available > 0` decides as
  before. The controller never rewrites that reason once `replicas == updated`, so a Recreate
  rollback keeps naming the ReplicaSet it left until the next rollout. Reading the
  `deployment.kubernetes.io/revision` annotation of the ReplicaSets instead would cost a third
  kubectl call per environment and refresh, and would leave that same stale reason.
- Prompt in the wrong place after k9s on a slow terminal (#181, fragment `fix-181-k9s-cursor.md`,
  `kind: fix`): when the cursor query before k9s gets no answer, `open::make_way_for_k9s` leaves
  the alternate screen before k9s and shows no splash; a known cursor keeps the splash. Why: a
  terminal with one saved-cursor slot lets k9s's own `?1049h` overwrite the shell's cursor with
  the splash's, and conveyor cannot put back a position it never read. The first fix left and
  re-entered the alternate screen after k9s, which only restored and saved the splash's cursor
  again; review round 1 showed it with a one-slot terminal model (`tests/open.rs`), so the
  splash is skipped instead. Keys typed while k9s starts are echoed on the shell screen
  (`docs/known-limits.md`).
- A watched pull request behind its base on a merge-queue base (#172, fragment
  `fix-172-watch-behind.md`, `kind: fix`): there the watch enqueues a `BEHIND` pull request
  whose `reviewDecision` is `APPROVED` or empty, since the queue builds its own merge group and
  does not need the branch up to date. `BEHIND` does not say every other requirement is met
  (unresolved conversations, signed commits, a required check that never reported), so `y`
  still turns auto-merge on for it where GitHub allows it, which queues it once they are met,
  and an enqueue GitHub refuses ends the watch with GitHub's own words in the footer
  (`docs/known-limits.md`). A plain base asking for an up-to-date branch refuses the merge, so
  there `BEHIND` waits as before. `CHANGES_REQUESTED` ends the watch before the merge state is
  read, as before. Phase 99 (#198) adds the states of a failed enqueue, a landed re-add, an
  approval wait and a hidden tab: [plans/phase-99-watch-gaps.md](phase-99-watch-gaps.md). The
  merge states the watch sees, once green and not queued:

  | Merge state | On a merge-queue base | On a plain base | Test in `tests/watch/` |
  | --- | --- | --- | --- |
  | `CLEAN`, `HAS_HOOKS`, `UNSTABLE` | enqueues; re-adds after a kick; no auto-merge at `y` | merges; no auto-merge at `y` | `merge.rs`, `queue.rs` (unchanged) |
  | `BEHIND`, `reviewDecision` `APPROVED` or empty | enqueues; re-adds after a kick (was: waits forever); auto-merge at `y` where allowed | waits; auto-merge at `y` where allowed | `queue.rs`: `a_behind_pull_request_on_a_merge_queue_base_is_added_to_the_queue`, `an_approved_behind_pull_request_on_a_merge_queue_base_is_added_to_the_queue`, `a_behind_pull_request_kicked_from_the_merge_queue_is_added_back`, `watching_a_behind_pull_request_on_a_merge_queue_base_turns_auto_merge_on`; `merge.rs`: `a_behind_pull_request_on_a_plain_base_waits` |
  | `BEHIND`, `reviewDecision` `REVIEW_REQUIRED` or unknown | waits; auto-merge at `y` where allowed | waits; auto-merge at `y` where allowed | `queue.rs`: `an_unapproved_behind_pull_request_on_a_merge_queue_base_waits`, `a_behind_pull_request_with_an_unknown_review_on_a_merge_queue_base_waits`, `watching_an_unapproved_behind_pull_request_on_a_merge_queue_base_turns_auto_merge_on` |
  | `BEHIND`, its enqueue refused (a requirement `BEHIND` hid) | ends; footer `stopped watching #N: <GitHub's refusal>`; the write's own mark | (never sent) | `queue.rs`: `a_refused_enqueue_of_a_behind_pull_request_ends_the_watch_with_github_s_reason` |
  | `BLOCKED`, `UNKNOWN` | waits | waits | `merge.rs`, `queue.rs` (unchanged) |
  | `DIRTY` | ends with a mark | ends with a mark | `judge.rs` (unchanged) |
  | `DRAFT` | ends (the draft flag) | ends (the draft flag) | `judge.rs` (unchanged) |

- A watched pull request merges without GitHub's auto-merge (#197 and #200, fragment
  `fix-197-watch-without-auto-merge.md`, `kind: fix`): `y` on `w` sends nothing, a green and
  mergeable pull request gets `m`'s write (left to GitHub only where auto-merge is already on and
  the base has no merge queue), a merge by any route ends
  the watch as merged, and on a base without a merge queue a behind pull request ends the watch
  with a mark asking for an update instead of waiting forever. Why: auto-merge added states
  without adding anything, and where it could not be turned on a green pull request behind its
  base waited silently. `a` in the `S` popup stays, by hand. The watch updating the branch itself
  was split off to #216. `gh pr merge` on a pull request it reads as merged exits 0 with only a
  warning (gh v2.103.3 source, `mergeContext.merged`), so that answer reads as the watch's own
  merge. A behind pull request ends the watch only when its `reviewDecision` is `APPROVED` or
  empty, as #172 enqueues it; one still waiting on a review waits. The #172 table, extended (once
  green, not queued, nothing of the row in flight):

  | State | On a merge-queue base | On a plain base | Test in `tests/watch/` |
  | --- | --- | --- | --- |
  | `y` on `w`, auto-merge allowed or not, any merge state | watches; nothing sent (was: auto-merge enabled where allowed and not mergeable now) | the same | `merge.rs`: `starting_a_watch_sends_nothing_even_where_auto_merge_is_allowed`; `queue.rs`: the two `…turns_auto_merge_on` tests of #172, now `…sends_nothing_at_the_start` |
  | `CLEAN`, `HAS_HOOKS`, `UNSTABLE`, auto-merge on | enqueues (unchanged) | waits for GitHub's auto-merge, then ends as merged (unchanged); `BEHIND` still ends as below, since auto-merge does not update the branch | `merge.rs`: `with_auto_merge_on_and_no_merge_queue_the_watch_leaves_the_merge_to_github` |
  | `BEHIND`, review `APPROVED` or empty | enqueues (#172, unchanged) | ends, even with a failed check, before any rerun; mark `! watch failed: behind its base; update the branch`; nothing sent (was: waits forever) | `behind.rs`: `a_behind_pull_request_on_a_plain_base_ends_the_watch_asking_for_an_update`, `a_behind_pull_request_with_a_failed_check_on_a_plain_base_ends_without_a_rerun` (replaces `merge.rs`: `a_behind_pull_request_on_a_plain_base_waits`) |
  | `BEHIND`, review `REVIEW_REQUIRED` or unknown | waits | waits | `queue.rs` (unchanged), `behind.rs`: `a_behind_pull_request_still_needing_a_review_on_a_plain_base_waits` |
  | A result reads `MERGED` (its own write, auto-merge, the web, anyone) | ends; footer `#N merged`; no mark (was: `stopped watching #N: it was merged`); only a tab whose query keeps merged pull requests shows this | the same | `judge.rs`: `a_merged_pull_request_ends_the_watch` |
  | A result reads `MERGED` while the watch's own merge is in flight | (an enqueue in flight: ends at once) | ends when that merge answers; the footer keeps `#N merged` | `merge.rs`: `the_watch_s_merge_answering_after_a_result_read_merged_keeps_saying_merged` |
  | Gone from its tab (the default query is `is:open`) | reads `gh pr view --json state` once: `MERGED` ends with `#N merged`, no mark; `CLOSED`, `OPEN` or a second failed read ends with `it left My PRs` (was: that, at once); a first failed read asks again on the next result; the count of failed reads starts over once the row is back; a state other than those three and a crashed read count as failed reads | the same | `left.rs`; `github/state.rs`: `a_state_it_does_not_know_is_a_failed_read`; `worker.rs`: `a_crashed_state_read_fails_that_pull_request_and_the_next_read_runs` |
  | Gone from its tab while its own merge or enqueue is in flight, the read answering `OPEN` or `CLOSED`, or failing | waits for the write's answer | waits; the merge going through ends it with `#N merged by its watch` | `merge.rs`: `a_state_read_answering_open_while_the_merge_is_in_flight_waits_for_the_merge`, `failed_state_reads_while_the_merge_is_in_flight_wait_for_the_merge` |
  | Its merge or enqueue refused as already merged | ends; lands the row and refreshes its tab; footer `#N merged`; no mark, no retry | the same (was: `its merge failed` with a mark, #200) | `queue.rs` (unchanged), `merge.rs`: `a_merge_refused_as_already_merged_ends_the_watch_as_merged_without_a_mark`, `a_merge_refused_as_already_merged_refreshes_my_prs`; `queue.rs`: `an_enqueue_refused_as_already_merged_refreshes_my_prs` |

- A watched pull request behind its base updates its branch and keeps watching (#216, fragment
  `fix-216-watch-updates-behind.md`, `kind: fix`): on a base without a merge queue, with
  `prs.update_method = "merge"`, a behind pull request whose review is approved or not required
  gets `u`'s update instead of ending the watch, and the watch follows the head that update
  creates. Draft #206 built it before the split; each race its review rounds 4 to 6 found has a
  row below. Every update spends a retry, an `already up-to-date` answer included, since the
  watch cannot tell a lagging merge state from one that flips. The update is sent before any
  rerun, even while checks run, since it restarts them. The #197 table's plain-base `BEHIND`
  row, replaced (open, at the watched head, not a draft, no conflicts or requested changes):

  | State | Before | Now | Test in `tests/watch/` |
  | --- | --- | --- | --- |
  | `BEHIND`, review `APPROVED` or empty, `update_method = "merge"`, nothing of the row in flight | ends; mark `behind its base; update the branch` | sends `u`'s update (`gh pr update-branch`, which takes no head, so it is not pinned: `docs/known-limits.md`), before any rerun of a failed check; a retry each | `behind.rs`: `a_behind_pull_request_on_a_plain_base_has_its_branch_updated`, `a_behind_pull_request_with_a_failed_check_is_updated_before_any_rerun` |
  | The same, no retry left | ends, as above | ends; mark `behind its base; no retries left after N tries` (`behind its base; retries are off (prs.watch_retries = 0)`) | `behind.rs`: `each_update_spends_a_retry`, `with_retries_off_a_behind_watch_ends_naming_why` |
  | The same, `update_method = "rebase"` | ends, as above | the same; never force-pushes | `behind.rs`: `with_rebase_updates_a_behind_watch_ends_with_a_mark` |
  | `BEHIND`, review `REVIEW_REQUIRED` or unknown | waits | waits (unchanged) | `behind.rs`: `a_behind_pull_request_still_needing_a_review_on_a_plain_base_waits` |
  | `BEHIND` on a merge-queue base | enqueues (#172) | the same | `queue.rs` (unchanged) |
  | A result fetched while its update is in flight, still on the old head | | waits | `behind.rs`: `a_result_fetched_before_the_update_answered_sends_nothing_more` |
  | Its update answered `PR branch updated` | | waits `FOLLOW_UP` and until a result of its tab shows a new head, then moves its pin there; asks `RefreshOnce` for its tab when hidden; a third result after `FOLLOW_UP` still on the pinned head (GitHub failed the update after answering) is judged as usual (review round 1) | `adopt.rs`: `an_updated_branch_moves_the_watch_to_its_new_head`, `a_result_still_on_the_old_head_after_an_update_sends_nothing_more`, `an_update_whose_head_never_shows_lets_the_watch_go_on_after_two_results`, `a_watch_s_update_on_a_hidden_tab_refreshes_that_tab_once`, `a_watch_s_update_timing_out_on_a_hidden_tab_refreshes_that_tab_once` |
  | A head it moved to, no check reported yet | | waits, even `CLEAN`; merges once a check shows and all pass, or on the second result still showing none, counted from `FOLLOW_UP` after the move (a repository without checks) | `adopt.rs`: `a_new_head_with_no_check_reported_yet_is_not_merged`, `a_head_with_no_checks_after_an_update_is_merged_on_the_second_result`, `results_right_after_the_move_do_not_count_towards_a_merge` |
  | A new head shown while its own or a hand update is in flight (round 4) | ends, `new commits were pushed` | adopts it at once; the later `PR branch updated` does not pin again, so a push after it still ends the watch | `adopt.rs`: `a_new_head_shown_before_the_update_answered_is_the_watch_s_own`, `a_push_after_an_adopted_head_still_ends_the_watch`, `a_new_head_shown_while_a_hand_update_runs_keeps_the_watch` |
  | Its update, or a hand one, timed out (round 5) | | keeps watching; waits `FOLLOW_UP`; asks `RefreshOnce` for its tab when hidden; adopts the next new head, until a result after `FOLLOW_UP` still shows the old head (it did not land) | `behind.rs`: `the_first_result_right_after_an_update_timed_out_sends_nothing_more`, `a_timed_out_update_still_behind_after_the_wait_is_sent_again`; `adopt.rs`: `an_update_that_timed_out_keeps_watching`, `a_timed_out_update_that_landed_keeps_the_watch_on_the_new_head`, `a_timed_out_update_that_did_not_land_stops_adopting_new_heads`, `a_hand_update_that_timed_out_keeps_the_watch_on_the_new_head` |
  | `u` by hand on a watched pull request answered `PR branch updated` (round 4) | ends, `new commits were pushed` | moves the pin, as its own update does | `adopt.rs`: `a_branch_updated_by_hand_on_a_watched_pull_request_keeps_the_watch` |
  | A hand update's new head, no check reported yet (round 5) | | the countdown starts from the move, not from the answer | `adopt.rs`: `a_head_moved_to_by_a_hand_update_waits_for_its_checks_from_the_move` |
  | Its update answered `PR branch already up-to-date` (round 6) | | waits `FOLLOW_UP`; sends no update on that head through two more results still reading `BEHIND`, then updates again on the third (the base moved again, review round 1), or as soon as a result after `FOLLOW_UP` reads a known state other than `BEHIND` (`UNKNOWN` and results inside the wait keep the hold, review round 2) and then `BEHIND` again, a retry each; after an earlier `PR branch updated` or timeout on the same head, it also waits for the late new head and adopts it (review round 2); an answer for a head the watch already left holds nothing (review round 1) | `behind.rs`: `stale_behind_results_after_an_up_to_date_answer_send_nothing`, `a_lasting_behind_after_an_up_to_date_answer_is_updated_again_on_the_third_result`, `an_up_to_date_branch_is_updated_again_once_its_merge_state_moves`, `an_up_to_date_answer_spends_its_retry`, `an_up_to_date_answer_for_a_head_the_watch_left_does_not_hold_the_new_one`, `an_unknown_merge_state_after_an_up_to_date_answer_keeps_the_hold`, `a_moved_merge_state_inside_the_wait_after_an_up_to_date_answer_keeps_the_hold`; `adopt.rs`: `an_up_to_date_answer_after_a_timed_out_update_adopts_the_late_head`, `an_up_to_date_answer_after_an_update_whose_head_showed_late_adopts_it` |
  | Its update hit conflicts | | ends; the update's own mark `! update failed: has conflicts…`; footer `stopped watching #N: has conflicts with its base` | `behind.rs`: `an_update_that_hits_conflicts_ends_the_watch` |
  | Its update refused otherwise | | ends; the update's own mark; footer `stopped watching #N: its update failed` | `behind.rs`: `an_update_refused_ends_the_watch_with_its_own_mark` |
  | Any other new head | ends, `new commits were pushed` | the same | `judge.rs` (unchanged) |
  | The `w` dialog, `update_method = "merge"` and a retry or more | says what it merges and reruns | adds `On a base without a merge queue it also updates a behind branch, which spends a retry.` | `merge.rs`: `the_watch_confirm_says_it_updates_a_behind_branch` |
  | The `w` dialog, `update_method = "rebase"` or no retries | says what it merges and reruns | adds `On a base without a merge queue it stops if its branch falls behind.` | `merge.rs`: `with_rebase_updates_the_watch_confirm_says_it_stops_on_a_behind_branch` |

- A branch the watch updated itself waits for its CI and is followed only when the watch made
  it (#242, fragment `fix-242-watch-own-update.md`, `kind: fix`): the should findings left after
  the third review round of #240 (#216's pull request). Rounds 2 and 3 of #240 each found a hole
  in how the watch follows its own update, both from counting results, so the counts became one
  rule in time (`LANDS_WITHIN`, a minute; `NO_CHECKS_AFTER`, two minutes): the wait for the new
  head is measured from the answer of the watch's own update, the wait for its checks from the
  move to it (review round 1: from the answer, a head first seen two minutes late was merged on
  that result); only the watch's own update moves the pin or reopens the wait. The #216 rows
  that change:

  | State | Before (#216) | Now | Test in `tests/watch/` |
  | --- | --- | --- | --- |
  | Its update answered `Updated` or timed out, results still on the pinned head | holds `Updated` through two results after `FOLLOW_UP`; a timeout holds nothing after `FOLLOW_UP` | both hold every write and adopt the next new head until a result on the pinned head comes a minute or more after the answer, then judge as usual (update again, or end out of retries) | `adopt.rs`: `an_update_whose_head_shows_late_is_still_adopted`, `an_update_whose_head_never_shows_lets_the_watch_go_on_after_a_minute`, `a_timed_out_update_that_did_not_land_stops_adopting_new_heads`; `behind.rs`: `a_timed_out_update_still_behind_after_the_wait_is_sent_again` |
  | A head it moved to, one check reported (a bot status) | merges at once when it passes | no write until a minute after the move; then a pending rollup waits as usual | `adopt.rs`: `a_status_reported_right_after_the_move_does_not_open_the_merge`, `an_updated_branch_moves_the_watch_to_its_new_head` |
  | A head it moved to, no check reported | merges on the second result after `FOLLOW_UP` from the move | merges once two minutes have passed since the move, or once a check shows after the first minute; a head first seen long after the answer waits the same (review round 1) | `adopt.rs`: `a_head_with_no_checks_after_an_update_waits_two_minutes_from_the_move_for_its_merge`, `a_new_head_with_no_check_reported_yet_is_not_merged`, `a_head_first_shown_long_after_the_update_is_not_merged_on_that_result` |
  | A head it moved to, `BEHIND` again or a failed check | updates again or reruns at once | the same, a minute after the move | `behind.rs`: `each_update_spends_a_retry`, `an_up_to_date_answer_for_a_head_the_watch_left_does_not_hold_the_new_one` |
  | A new head shown while a `u` by hand runs, or after it answered `Updated` or timed out, either update method | adopted | ends, `new commits were pushed` (as before #216) | `adopt.rs`: `a_new_head_shown_while_a_hand_update_runs_ends_the_watch`, `a_hand_update_that_timed_out_ends_the_watch_on_its_new_head`, `a_branch_rebased_by_hand_on_a_watched_pull_request_ends_the_watch` |
  | `already up-to-date` to its own update after an earlier `Updated` or timeout on the same head | waits for the late new head through two results | waits for it a minute from that answer | `adopt.rs`: `an_up_to_date_answer_after_a_timed_out_update_adopts_the_late_head`, `an_up_to_date_answer_after_an_update_whose_head_showed_late_adopts_it` |
  | `already up-to-date` to a `u` by hand after the watch's own `Updated` (review round 1) | waits for the late new head | reopens nothing; a new head ends the watch | `adopt.rs`: `a_hand_update_answered_up_to_date_after_the_window_adopts_no_new_head` |

  The wait for the new head ends only on a result on the old head, so it can outlast the minute
  by a refresh interval; ending it by time alone would end a watch whose own update GitHub
  showed late (review round 1, `docs/known-limits.md`). Outcome: the `w` dialog is unchanged; following only the watch's own heads keeps its rebase
  line true. A check that queues later than the minute (two with no check at all) on a base
  that does not require checks is still not waited for (`docs/known-limits.md`). The
  `already up-to-date` hold stays a count of results: it spends a retry at worst and opens no
  merge. An update GitHub shows more than a minute after its answer costs the watch a retry (a
  re-send that answers `already up-to-date`) and ends the watch when no retry is left
  (review round 2, `docs/known-limits.md`). Hurdles: `review-loop` a third patch to the counts would have been the third hole in
  one mechanism, so the rule was redesigned in time instead → code.

- Switching health periods during a rate limit no longer sends a burst of calls (#177, fragment
  `fix-177-health-limit.md`, `kind: fix`): the health worker keeps one `RateLimit` across
  readings, the time the limit lasts until and the step reached on the 1, 2, 4, 5 minute ladder.
  A reading's own four-waits give-up and its one call in flight once limited stay as phase 84
  decided (`plans/phase-84-health-parallel.md`, decisions 3 and 8). The states:

  | State | What the worker does | Popup | Test in `tests/fetch/health_carry.rs` |
  | --- | --- | --- | --- |
  | No limit kept, or one long over at step 0 | four calls at once, as before | `reading…` | `a_reading_with_no_limit_kept_sends_four_calls_at_once` |
  | A limit still running when a new reading starts | its first page waits what is left of it, at most the wait kept with it, then goes out alone; that wait is not one of its four | `waiting…` from the start | `a_reading_started_during_a_limit_waits_out_what_is_left_before_its_first_call` |
  | That first page answers, the reading not limited itself | four calls at once again | `reading…` | `a_reading_whose_first_page_answers_after_the_kept_wait_goes_back_to_four_calls` |
  | That first page lost to the network | asked again after 2, 4, 8 s as the page sent after the wait; once it answers, four calls again unless the reading was limited itself | `reading…` | `a_first_page_lost_to_the_network_after_the_kept_wait_still_goes_back_to_four_calls` |
  | The clock set back during a limit | the time left is cut to the wait kept with it | `waiting…` | `a_clock_set_back_cannot_stretch_the_kept_wait` |
  | The next reading after that wait answered (#218) | four calls at once: the page sent after the wait cleared the kept limit | `reading…` | `a_page_that_answers_after_a_wait_clears_the_kept_limit_set_by_a_clock_set_back` |
  | A newer limit met while that page waited (the writer's catch-up search shares the limit) | the newer limit is kept; the next reading waits what is left of it | `waiting…` | `a_page_answering_after_its_wait_keeps_a_newer_limit_met_meanwhile` |
  | A newer reading already asked for when it starts during a limit | no report, `News::Abandoned`, as before | unchanged | `a_reading_skipped_during_a_limit_reports_nothing` |
  | The limit over at most 5 minutes (the largest step) ago, its step kept | four calls at once; a new limit waits the ladder's next step, not 1 minute again | `reading…`, then `waiting…` | `a_limit_after_an_earlier_one_ran_out_waits_the_next_step` |
  | The limit over more than 5 minutes ago (#218) | four calls at once; the reading's step starts from 0, so a new limit waits 1 minute | `reading…`, then `waiting…` | `a_limit_that_ended_longer_ago_than_the_largest_wait_starts_the_next_at_one_minute` |
  | A call succeeds after a wait | the page sent after the wait, or any page while no limit runs, puts the kept step back to the start for the next reading only, and the page sent after the wait clears the kept limit too (#218); a further limit in the same reading climbs from the reading's own step, so the ladder never restarts within a reading | `reading…` | `a_call_that_succeeds_resets_the_step_for_the_next_reading` |
  | Pages in flight when another page hit the limit answer | counted; the kept step stays | `waiting…` | `pages_in_flight_when_the_limit_hit_keep_the_step` |
  | A reading dropped by a newer one mid-wait | the limit is kept; the newer reading waits what is left | the newer reading's `waiting…` | `a_reading_dropped_mid_wait_leaves_the_rest_of_the_wait_to_the_next` |
  | A fifth limit in one reading | the reading fails and keeps the limit for the ladder's next step, so `r` waits before it calls | `could not read: …`, then `waiting…` on `r` | `a_reading_that_gives_up_keeps_the_limit_for_the_next` |

  Why: GitHub asks a client to keep waiting longer after a limit, and a new reading that started
  over at four calls and a one-minute wait sent four limited calls per period switch.

- A Deployed card says how to log back in when a cluster's Teleport connection drops (#203,
  fragment `fix-203-teleport-login-hint.md`, `kind: fix`): a row whose Deployment call timed
  out, on a context whose kubeconfig user runs `tsh kube credentials --kube-cluster=<name>`,
  adds `logged out? tsh kube login <name>` to its card and the details pane. The kubeconfig
  is read with one `kubectl config view -o json` per fetch of a deploy, and only when one of its
  Deployment calls timed out, so a healthy refresh costs no extra call. The states:

  | Deployment call | The context's kubeconfig user | Card and details | Test in `tests/fetch/teleport.rs` |
  | --- | --- | --- | --- |
  | timed out | `exec.command` named `tsh`, args `kube credentials … --kube-cluster=<name>` | the timeout, then `logged out? tsh kube login <name>` | `a_timed_out_row_on_a_tsh_context_says_how_to_log_in_again` |
  | timed out | the same, written `--kube-cluster <name>` | the timeout, then the hint | `the_two_argument_kube_cluster_form_names_the_cluster_too` |
  | timed out, the env's `context` empty | the kubeconfig's `current-context` is such a `tsh` context | the timeout, then the hint | `a_timed_out_row_with_no_context_takes_the_current_context_of_the_kubeconfig` |
  | timed out | another exec (`aws`, `gke-gcloud-auth-plugin`), or `tsh` without `kube credentials` or `--kube-cluster=` | the timeout only, as today | `a_timed_out_row_on_another_exec_reads_as_today` |
  | timed out | no exec (a token or a client certificate), or no such context or user | the timeout only, as today | `a_timed_out_row_without_an_exec_reads_as_today` |
  | timed out | the kubeconfig unreadable (`config view` fails, times out or is not JSON) | the timeout only, as today | `a_timed_out_row_with_an_unreadable_kubeconfig_reads_as_today` |
  | failed naming `Active profile expired` or `executable tsh failed` (#229) | a `tsh` context as above | the error, then the hint | `an_expired_tsh_session_on_a_tsh_context_says_how_to_log_in_again`, `a_failed_tsh_exec_plugin_on_a_tsh_context_says_how_to_log_in_again` |
  | another failure (a `NotFound`, a missing kubectl) | any | as today; the kubeconfig is not read | `another_failure_on_a_tsh_context_reads_as_today_and_reads_no_kubeconfig` |
  | answered | any | as today; the kubeconfig is not read | `a_deploy_with_no_timeout_reads_no_kubeconfig` |

  The hint reads `logged out?` rather than claiming the session expired, since a proxy outage
  times out the same way. The card wraps it like a pull request title, so a long cluster name is
  never cut. The card and the details pane are drawn in `tests/deployed.rs`, `kubectl config view` through a
  shim in `tests/kube.rs`. The demo's `uat` now times out on a `tsh` context, and
  `docs/details.png` is shot 35 rows tall instead of 26 so the Deployed column reaches it.

- Merge queue health totals split `queued` exactly, and a second insight counts merges that
  skipped the queue (#211, fragment `fix-211-health-totals.md`, `kind: fix`). `totals` counts
  each add to the queue in the span once, in the row of what ended that stay, wherever that
  falls; the old rows counted a different event each, so last year could read 106.6%. A stay
  ends at the next removal, merge, add or push of its pull request; with none, it is still
  queued while the pull request is open, else removed otherwise. A merge skipped the queue only
  when no add of its pull request is open at that time or just ended merged, and only on a base
  the reading saw queued; there is no time bound. The states:

  | An add in the span, or a merge | What the reading holds | Row or insight | Test in `tests/parse_health.rs` |
  | --- | --- | --- | --- |
  | add | a `merged` removal after it | `merged` | `each_add_lands_in_the_row_of_what_ended_it` |
  | add | a merge after it, no removal | `merged` | `a_stay_ended_by_a_merge_without_a_removal_is_merged` |
  | add | a `failed_checks` removal after it | `kicked` | `each_add_lands_in_the_row_of_what_ended_it` |
  | add | any other removal after it | `removed otherwise` | `each_add_lands_in_the_row_of_what_ended_it` |
  | add | another add before any end | `removed otherwise` | `an_add_followed_by_another_add_before_any_end_is_removed_otherwise` |
  | add | no end after it yet, the pull request open | `still queued` | `each_add_lands_in_the_row_of_what_ended_it` |
  | add | no end after it, the pull request closed or merged | `removed otherwise` | `a_closed_pull_request_whose_add_has_no_end_was_removed_otherwise` |
  | add | a force-push after it, then a merge | `removed otherwise`, the merge skipped the queue | `a_push_ends_a_stay_and_a_later_direct_merge_skipped_the_queue` |
  | add | a commit dated inside the stay, then a kick (#218: a commit ends a stay unless the next queue event after it is a removal) | `kicked` | `a_commit_made_in_the_queue_and_pushed_after_the_kick_leaves_the_kick_counted`, `commits_made_in_the_queue_before_a_kick_leave_the_stay_kicked` |
  | add | a commit and no queue event after it | `removed otherwise` | `a_commit_with_no_queue_event_after_it_ends_its_stay_as_removed_otherwise` |
  | add | a commit, then a merge with no removal or add between | `removed otherwise`, the merge skipped the queue | `a_commit_in_the_queue_then_a_direct_merge_ends_the_stay_and_skips_the_queue` |
  | add | a commit inside the stay, kicked, added again, merged | `kicked`, not merged unchanged | `a_commit_made_in_a_kicked_stay_makes_the_later_merge_a_changed_one` |
  | add | kicked, then a merge with no add between | `kicked`, not merged unchanged, the merge skipped the queue | `a_kick_then_a_merge_that_skipped_the_queue_is_not_merged_unchanged` |
  | add in the span | its end after the span ends | the end's row | `an_add_in_the_span_is_judged_by_what_ended_it_after_the_span` |
  | add before the span | a `merged` removal and a merge inside it | in no row | `a_merge_whose_add_came_before_the_span_is_in_no_row` |
  | two adds | kicked, added again, merged | `queued 2`, `kicked 1`, `merged 1` | `a_pull_request_kicked_and_merged_was_queued_twice` |
  | merge in the span | a `merged` removal just before or after it | went through the queue | `a_merge_beside_its_merged_removal_went_through_the_queue` |
  | merge in the span | a `merged` removal 6 minutes before it | went through the queue | `a_merged_removal_minutes_before_its_merge_still_vouches_for_it` |
  | merge in the span | no add of its pull request | skipped the queue | `a_merge_with_no_merged_removal_skipped_the_queue` |
  | merge in the span | its last stay ended kicked or removed before it | skipped the queue | `a_merge_after_a_stay_that_ended_otherwise_skipped_the_queue` |
  | merge in the span | before the first add the reading saw | not counted | `a_merge_before_the_first_add_the_reading_saw_is_not_counted` |
  | merge in the span | into a base the reading never saw queued | not counted | `a_merge_into_a_branch_the_queue_never_saw_did_not_skip_it` |

  `still queued` is drawn only when it is not 0, above the closing `└`; each insight only when
  its count is above 0 and it fits, added one at a time with the flaky one first, and the
  heading only with one of them (`tests/health/insights.rs`, `tests/health/open.rs`). A kick
  belongs to its add's time everywhere: the `kicked` row, the kicked-then-merged-unchanged
  count, the chart's bars and `b` (`tests/health/chart.rs`, `tests/health/keys.rs`), so a
  selected bar's tree, its height and `b` agree.

  No time bound: this repository has no merge queue (none of its last 30 merges has a queue
  event), so the gap between the `merged` removal and the `MergedEvent` could not be measured;
  a first build guessed 5 minutes, and review replaced it with the stay rule, which needs no
  gap. Declined: a repository that turns its queue off mid-period reads every later merge as
  skipping it (`docs/known-limits.md`). With the totals split exactly, the known limit "a branch
  percentage can pass 100%, or read `–` beside a count" no longer holds and is removed. The
  demo now merges a few pull requests without the queue, so `docs/queue-health.png` shows both
  insights.

- A failed page in My PRs keeps the rows after it and the selection (#262, fragment
  `fix-262-failed-page-keeps-rows.md`, `kind: fix`): left from the last review round of #260
  (phase 100). A refresh whose later page failed used to replace the column with the pages that
  loaded and drop `refresh::Pages` back to them, so the rows of the failed pages vanished until
  the next move onto the last row, and a selected one sent the selection to the first row. Each
  row now carries the page it was read on (`PullRequest::page`); a partial result keeps the old
  rows it did not bring back whose page is the last one read or later, since a row of the last
  page read can have been pushed onto the failed one (review round 1), and drops the ones gone
  from an earlier page. A row closed on the last page read stays until a full read, so with only
  page 1 read a closed row of page 1 stays too. A refresh
  keeps the page count, so the next one reads every page again; a page that keeps failing costs
  one failing call per refresh, with the error shown. Kept rows are stale until their page reads
  again, as a failed fetch keeps all its rows, so the watch reads only the rows the last result
  brought back (`PrsStage::read_in` skips the rows `PrsStage` kept) and counts a kept row as
  gone, as before: a watched pull request on
  a page that keeps failing still ends with `it left My PRs` (#263).

  | Result | Rows | `Pages` (loaded, wanted) | Watch on a kept row | Test |
  | --- | --- | --- | --- | --- |
  | a refresh of L pages, page k > 1 fails | pages before k from the result, pages k to L kept | unchanged | gone, reads its state | `tests/prs/paging.rs`: `a_refresh_whose_later_page_failed_keeps_its_rows_and_the_selection_and_shows_the_error`; `tests/refresh.rs`: `a_refresh_whose_later_page_failed_keeps_reading_every_page`; `tests/watch/left.rs`: `a_watch_on_a_row_kept_from_a_page_that_failed_still_ends_when_merged` |
  | a row gone from a page before the last that read | dropped | as above | - | `a_row_gone_from_a_page_before_the_last_that_loaded_goes_even_when_a_later_page_failed` |
  | a row of the last page read pushed onto the failed one (review round 1) | kept, stays selected | as above | gone, reads its state | `a_row_pushed_from_the_last_page_that_loaded_onto_the_one_that_failed_stays_selected`; `tests/watch/left.rs`: `a_watch_on_a_row_pushed_onto_a_page_that_failed_still_ends_when_merged` |
  | the new page asked for, or a page before it, fails | as above | wanted back to loaded, so the next move asks again | as above | `a_new_page_whose_read_failed_on_an_earlier_page_is_put_back`, `a_failed_new_page_is_dropped_so_a_refresh_reads_what_loaded_and_the_next_move_asks_again` |
  | an ask while a refresh fails a later page | as above | keeps the ask | - | `an_ask_made_while_a_refresh_failed_on_a_later_page_still_reads_its_page` |
  | a move onto the last row after a partial result | - | asks page L + 1; a refresh of L pages does not end the ask | - | `an_ask_after_a_later_page_failed_waits_for_the_page_after_the_kept_ones` |
  | `S` after a later page failed (review round 2) | - | - | - | refused on a kept row, allowed on a row the result brought back, refused on every row after a whole failed fetch: `s_acts_on_a_row_a_refresh_brought_back_while_a_later_page_failed`, `s_refuses_on_a_row_kept_from_a_page_that_failed`, `s_refuses_on_every_row_once_a_whole_refresh_failed_after_a_later_page_failed` |
  | a mark after a later page failed (review round 2) | - | - | - | stays on a kept row, goes with a row gone from a page read (the skip of `prune_failures` from #260 is removed): `a_mark_on_a_row_kept_from_a_page_that_failed_stays_on_it`, `a_mark_on_a_row_that_left_a_page_that_loaded_goes_even_when_a_later_page_failed` |
  | a watched row kept on the old head after the watch's update | kept | - | does not end the wait for the new head | `tests/watch/adopt.rs`: `a_row_kept_on_the_old_head_from_a_page_that_failed_does_not_close_the_wait_for_the_new_head` |

- A watched pull request on a page of My PRs that keeps failing stays watched (#263, fragment
  `fix-263-watch-failing-page.md`, `kind: fix`): left from the last review round of #260 and
  narrowed by #262. After #262 the watch skipped the rows a partial result kept and counted them
  as gone, so a watched row on a page that kept failing ended with `it left My PRs` on about the
  third failing result (two misses, then two failed page walks) while it was still on screen. A
  kept row is now neither judged nor counted as gone (`Verdict::Kept`, `Watch::kept`): the watch
  reads its state on every result that keeps it, with no two-misses wait, no page walk and no
  failed walk; `MERGED` and `CLOSED` end it as for a gone row, `OPEN` keeps watching. A failed
  read of a kept row does not count either, since the row is on screen and the network is what
  fails. A watched pull request missing from every row whose walk fails twice keeps the bound
  and ends with `its page of My PRs keeps failing`.

  | Result | Watch | Test |
  | --- | --- | --- |
  | a kept row, `OPEN`, on every failing result | keeps watching, one state read per result, no page asked | `tests/watch/left.rs`: `an_open_watch_on_a_row_kept_from_a_page_that_keeps_failing_keeps_watching` |
  | a kept row, `CLOSED`, on the first result that keeps it | ends with `it left My PRs` | `a_watch_on_a_kept_row_reads_its_state_on_the_first_result_that_keeps_it` |
  | a kept row, `MERGED` | ends with `#N merged` | `a_watch_on_a_row_kept_from_a_page_that_failed_still_ends_when_merged` |
  | a kept row, its state read failing | keeps watching, reads again on the next result | `failed_state_reads_on_a_kept_row_do_not_end_the_watch` |
  | a row never loaded, its page walk failing twice | ends with `its page of My PRs keeps failing` | `an_open_watch_whose_page_keeps_failing_ends_after_the_second_failed_walk_saying_so` |
