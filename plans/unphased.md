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
  | Steady, every pod unready | done but for `A == 0` | `◐ rolling out D/D` beside the red `‼ 0 of D available`; accepted, the health says it | none |
  | Crash loop of an older template, image without a sha | in flight, `A < U` | `◐ rolling out U/D` | `a_template_without_a_sha_never_excuses_a_crash_loop_without_one` |
  | Paused | `spec.paused` or `DeploymentPaused` | its marker | `a_paused_deployment_is_not_rolling_out` |
  | Stalled | `ProgressDeadlineExceeded` | its marker, `⚠ rollout stalled` | `a_stalled_rollout_is_not_rolling_out` |
  | Generation unobserved | `observedGeneration < generation` | `◐ rolling out U/D` | `a_deployment_whose_generation_is_not_yet_observed_is_rolling_out` |
  | Recreate rollback with one pod available; scale-up from zero | stale `NewReplicaSetAvailable` | the first reads done, the second `◐ rolling out`; open in #192 | none |
  | Broken image, first new pod crash-looping | in flight, `U < D` | `◐ rolling out U/D` until the progress deadline (`docs/known-limits.md`) | none |

  Why: the controller sets `NewReplicaSetAvailable` when a rollout completes and keeps it through
  scale-ups and pods turning unready, so those read done, pods read or not. A rollback to an
  existing ReplicaSet can keep that reason stale for its whole rollout; the counts
  (`replicas == updated`, `available > 0`) still show it while old pods remain or nothing is
  available, and one that already has new pods available reads done.
- Prompt in the wrong place after k9s on a slow terminal (#181, fragment `fix-181-k9s-cursor.md`,
  `kind: fix`): when the cursor query before k9s gets no answer, `open::make_way_for_k9s` leaves
  the alternate screen before k9s and shows no splash; a known cursor keeps the splash. Why: a
  terminal with one saved-cursor slot lets k9s's own `?1049h` overwrite the shell's cursor with
  the splash's, and conveyor cannot put back a position it never read. The first fix left and
  re-entered the alternate screen after k9s, which only restored and saved the splash's cursor
  again; review round 1 showed it with a one-slot terminal model (`tests/open.rs`), so the
  splash is skipped instead. Keys typed while k9s starts are echoed on the shell screen
  (`docs/known-limits.md`).

- A watch held by an approval (#170, fragment `fix-170-watch-approval.md`, `kind: fix`): a
  check run whose `status` is `WAITING` (an environment approval, a wait timer or a custom
  protection rule) no longer counts as running for the watch's verdict, nor does a run whose
  only unfinished checks are such checks (`Check::waits_for_approval`, `Check::run_held_by`, the
  name of its waiting job, read from the raw nodes), nor a newer run of the same workflow open
  only for one (`Check::newer_run_working`). GitHub refuses to rerun a run that has not
  completed, so the watch reruns finished runs only. When every failure left sits in a held run,
  it asks `repos/<owner>/<repo>/actions/runs/<run>/pending_deployments` once per held run
  (`Request::Approval`) and ends, naming the waiting job, only when a pending environment lists
  reviewers; a timer, no reviewers or a failed call keep it waiting, as before this change.
  `REQUESTED` is a short state before the queue and stays running. A run is held only when
  every page of checks was read. The card still draws the check as pending, and `f` is
  unchanged. No bounded wait. The states:

  | Check states on a result of the watch's tab | What the watch does | Test |
  | --- | --- | --- |
  | A failed check, and a check `WAITING` in another run | reruns the failed run | `a_failed_check_beside_a_job_waiting_for_an_approval_is_rerun` |
  | A failed check in a held run, and a failed check in a finished run | reruns the finished run only | `only_the_finished_run_is_rerun_beside_one_held_by_an_approval` |
  | Every failure left sits in held runs, not asked yet | asks `pending_deployments` once per held run, waits | `a_failure_held_by_a_waiting_job_asks_github_what_it_waits_for` |
  | The same, a pending environment lists reviewers | ends with a mark: `<job> waits for an approval` | `a_failure_held_by_an_approval_ends_the_watch_naming_the_job` |
  | The same, no environment lists reviewers (a wait timer, a custom rule) | keeps waiting, asks no more | `a_failure_held_by_a_wait_timer_keeps_waiting` |
  | The same, the call fails | keeps waiting, asks no more | `a_failed_question_about_a_waiting_job_keeps_waiting` |
  | A failure in a held run, and a failure that can never be rerun (a status, another app) | ends with a mark: `a failing check cannot be rerun` | `a_failure_with_no_run_beside_a_held_one_cannot_be_rerun` |
  | A failed check whose run also has a `QUEUED`, `IN_PROGRESS`, `PENDING` or `REQUESTED` check | waits, as before | `a_failed_check_whose_run_has_not_concluded_yet_is_waited_for` |
  | A check `QUEUED`, `IN_PROGRESS`, `PENDING` or `REQUESTED` beside a failure, or no contexts and a `PENDING` rollup | waits, as before | `the_watch_waits_while_a_check_still_runs` |
  | A failed check of an older finished run, a newer run of its workflow open only for a `WAITING` job | reruns the older run | `a_newer_run_waiting_only_for_an_approval_does_not_hold_an_older_failure` |
  | A failed check under a newer run of its workflow still running otherwise | waits, as before | `a_failed_check_under_a_newer_run_still_running_is_waited_for` |
  | Every other check green, one `WAITING` | settles as if green: waits while `mergeStateStatus` is `BLOCKED` (a required check, `docs/known-limits.md`), merges when GitHub says it can | `a_job_waiting_for_an_approval_that_is_not_required_does_not_hold_the_merge` |
  | Checks cut at `MAX_CHECK_PAGES` (`hasNextPage` still true) | no run is held: a held run counts as running | covered by parsing only: `a_run_is_not_approval_only_when_checks_were_cut` |

  Watch tests are in `tests/watch/approval.rs`. Parsing, in `tests/parse_prs.rs`:
  `a_check_waiting_for_an_approval_says_so`, `a_run_open_only_for_an_approval_says_so`,
  `a_held_run_names_its_waiting_job_even_when_a_newer_run_hides_it`,
  `a_newer_run_open_only_for_an_approval_is_not_working` and
  `a_run_is_not_approval_only_when_checks_were_cut`. The reply of `pending_deployments`, in
  `tests/fetch/runs.rs`, from `tests/fixtures/pending-deployments-*.json` (GitHub's documented
  shape, invented `acme` data: no capture of a held run was at hand).
