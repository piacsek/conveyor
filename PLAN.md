# conveyor plan

The index of phases and the backlog. Each phase's plan, outcome and hurdles live in its own
file under `plans/`; its time and tokens are a row of [`plans/metrics.md`](plans/metrics.md).
Releases and fixes that had no phase are in [`plans/unphased.md`](plans/unphased.md).

## Phases

| Phase | Plan | Release |
| --- | --- | --- |
| 0–4 | [the approved plan of 2026-09-10](plans/original-plan.md): setup, My PRs, Merge queue, Main builds, Deployed | v0.0.1 to v0.4.0 |
| 5 | [cards, build details, static logo](plans/phase-5-cards.md) | v0.5.0, v0.5.1 |
| 6 | [zoom, deployed cards, full-height selection](plans/phase-6-zoom-and-cards.md) | v0.6.0 |
| 7 | [keys and the deployed lookup (requested 2026-09-10)](plans/phase-7-keys-and-lookup.md) | v0.6.1, v0.7.0 |
| 8 | [one highlight, a quiet details pane, and a keymap for PR *and* build](plans/phase-8-cards-and-keys.md) | v0.8.0, v0.9.0 |
| 9 | never used as a phase number; v0.9.0 is the follow-up in phase 8 | |
| 10 | [the merge queue shows its build](plans/phase-10-queue-run-details.md) | v0.10.0 |
| 11 | [the run speaks for the queue entry, and `⊘` means cancelled](plans/phase-11-queue-run-status.md) | v0.11.0 |
| 12 | [two things the cards were getting wrong](plans/phase-12-cards.md) | v0.12.0 |
| 13 | [a filter you can keep, keys that say what they do, and the red build's log](plans/phase-13-filter-keys-log.md) | v0.13.0, v0.13.1 |
| 14 | [My PRs: authored OR assigned, deduplicated](plans/phase-14-assigned-prs.md) | v0.14.0 |
| 15 | [steady jobs (no duplicates, no blink)](plans/phase-15-steady-jobs.md) | v0.14.1 |
| 16 | [PR icon on My PRs cards](plans/phase-16-pr-icon.md) | v0.15.0 |
| 17 | [a cancelled run's leftover job does not fail a PR card](plans/phase-17-superseded-runs.md) | v0.15.1 |
| 18 | [elapsed time on every check and job line](plans/phase-18-check-times.md) | v0.16.0 |
| 19 | [`X` reruns failed jobs (Main builds and My PRs)](plans/phase-19-rerun.md) | v0.17.0 |
| 20 | [`M`: merge the selected pull request after a y/n prompt](plans/phase-20-merge.md) | v0.18.0 |
| 21 | [`U` updates the selected PR's branch with its base](plans/phase-21-update-branch.md) | v0.19.0 |
| 22 | [reruns from GitHub, and a reload after every PR write](plans/phase-22-rerun-attempts.md) | v0.19.1 |
| 23 | [a second My PRs reload after `X` and `U`](plans/phase-23-follow-up-reload.md) | v0.19.2 |
| 24 | [`c` opens the changelog in the app](plans/phase-24-changelog.md) | v0.20.0 |
| 25 | [the gaps left by phase 24](plans/phase-25-changelog-gaps.md) | v0.20.1 |
| 26 | [`S` is the one key that changes things](plans/phase-26-manage.md) | v0.21.0 |
| 27 | [the `S` popup without its hint line](plans/phase-27-manage-no-hint.md) | v0.21.1 |
| 28 | [a log file](plans/phase-28-log.md) | v0.22.0 |
| 29 | [`m` adds to the merge queue where auto-merge is off](plans/phase-29-merge-queue.md) | v0.21.2 |
| 30 | [deploy health on Deployed cards and a fuller `d` pane](plans/phase-30-deploy-health.md) | v0.23.0 |
| 31 | [a kubectl that hangs is cut off](plans/phase-31-kubectl-deadline.md) | v0.23.1 |
| 32 | [the environments are read at the same time](plans/phase-32-parallel-deploy-fetch.md) | v0.23.2 |
| 33 | [check a pull request out from the `S` popup](plans/phase-33-checkout.md) | v0.24.0 |
| 34 | [the close offer reads `close PR`](plans/phase-34-close-pr-label.md) | v0.24.1 |
| 35 | [one call resolves every build's pull request](plans/phase-35-batched-pull-lookup.md) | v0.24.2 |
| 36 | never ran; see [releases and fixes outside a phase](plans/unphased.md) | |
| 37 | [the pipeline picks the version, a pull request cannot](plans/phase-37-automatic-versions.md) | v0.24.2 |
| 38 | [manage several pull requests at once](plans/phase-38-parallel-writes.md) | v0.25.0 |
| 39 | [a failed action stays on its card](plans/phase-39-failed-write-marks.md) | v0.26.0 |
| 40 | [tabs in the My PRs column, switched with Tab or 1-9](plans/phase-40-column-tabs.md) | v0.28.0 |
| 41 | [the column titles can be renamed in the config](plans/phase-41-column-titles.md) | v0.29.0 |
| 42 | [tabs in the Merge queue column, one per repository](plans/phase-42-queue-tabs.md) | v0.30.0 |
| 43 | [resize and the tick clock](plans/phase-43-resize-and-tick.md) | v0.30.1 |
| 44 | [My PRs tabs load and refresh in the background](plans/phase-44-background-tabs.md) | v0.31.0 |
| 45 | [each release lists only its own changes](plans/phase-45-release-notes.md) | none |
| 46 | [one generic worker](plans/phase-46-generic-worker.md) | v0.31.1 |
| 47 | [a failure records what kind it is](plans/phase-47-failure-kinds.md) | v0.31.2 |
| 48 | [the help view says Esc dismisses the error on a card](plans/phase-48-esc-help-wording.md) | v0.31.4 |
| 49 | [`conveyor --demo`](plans/phase-49-demo.md) | v0.33.0 |
| 50 | [no required Nerd Font](plans/phase-50-plain-icons.md) | v0.34.0 |
| 51 | [install conveyor with Nix](plans/phase-51-nix-flake.md) | v0.32.0 |
| 52 | [the Nix flake builds with the pinned Rust](plans/phase-52-flake-pinned-rust.md) | v0.34.3 |
| 53 | [casts that can lose a value fail the gates](plans/phase-53-cast-lints.md) | v0.34.1 |
| 54 | [a crashed background worker shows up where its result would have](plans/phase-54-worker-panics.md) | v0.34.2 |
| 55 | [a place for early users to ask, report and pick up work (#99)](plans/phase-55-contributing.md) | none |
| 56 | [each phase's outcome, hurdles and numbers live with its plan](plans/phase-56-plans-split.md) | none |
| 57 | [the sweep gathers its own data and asks for itself](plans/phase-57-sweep-tooling.md) | none |
| 58 | [the privacy scrub checks what is about to be committed (#120)](plans/phase-58-scrub-staged.md) | none |
| 59 | [a `gh` call that never returns no longer freezes its column (#124)](plans/phase-59-gh-deadline.md)| v0.35.1 |
| 60 | [the guidelines say only the rules (#125), after the first sweep](plans/phase-60-guidelines.md) | none |
| 61 | [two pull requests with the same number in different repositories stay apart (#121)](plans/phase-61-repo-row-key.md) | v0.34.5 |
| 62 | [Main builds reads the repository's own default branch (#123)](plans/phase-62-builds-branch.md) | v0.35.0 |
| 63 | [the flake build runs only when its inputs change, and gates the merge (#117)](plans/phase-63-flake-gate.md) | none |
| 64 | [titles with emoji or CJK characters keep inside their dialog and card (#111)](plans/phase-64-display-width.md) | v0.35.2 |
| 65 | no phase: swept by phase 60, which read up to 68 | none |
| 66 | [Main builds follows the Merge queue's repository (#114)](plans/phase-66-builds-per-repo.md) | v0.35.3 |
| 67 | [the release scripts read `cargo metadata` with a JSON parser (#126)](plans/phase-67-cargo-metadata.md) | none |
| 68 | [a config value that would break conveyor or be ignored is refused at load (#122)](plans/phase-68-config-values.md) | v0.35.4 |
| 69 | [Merge queue and Main builds share one row of repository tabs (#138)](plans/phase-69-repo-tabs.md) | v0.36.0 |
| 70 | [the sweep of phases 61 to 69 (#141)](plans/phase-70-sweep.md) | none |
| 71 | [each repository merges with its own merge method (#112)](plans/phase-71-repo-merge-method.md) | v0.37.0 |
| 72 | [approve a pull request from the `S` popup (#113)](plans/phase-72-approve.md) | v0.38.0 |
| 73 | [the README shows conveyor moving: a recording below the screenshot (#97)](plans/phase-73-readme-demo.md) | none |
| 74 | [the Deployed column has tabs, one per deployed system](plans/phase-74-deployed-tabs.md) | v0.39.0 |
| 75 | no phase: swept by phase 80, which read 70 to 82 | none |
| 76 | [take a pull request out of the merge queue, or move it to the front, from the Merge queue column](plans/phase-76-queue-actions.md) | v0.40.0 |
| 77 | [the focused column's border has the colour of the selected card's bar](plans/phase-77-focused-border.md) | v0.41.0 |
| 78 | [open k9s on an environment's pods from the Deployed column (#152)](plans/phase-78-k9s.md) | v0.42.0 |
| 79 | [the development process of harbour, brought back](plans/phase-79-harbour-process.md) | v0.41.1 |
| 80 | [the sweep of phases 70 to 82 (#154)](plans/phase-80-sweep.md) | none |
| 81 | [how often failing builds kick pull requests out of the merge queue (#157)](plans/phase-81-queue-health.md) | v0.43.0 |
| 82 | [merge queue health over this quarter, this year and last year (#160)](plans/phase-82-longer-health.md) | v0.44.0 |
| 83 | [watch a pull request: conveyor reruns its flaky checks until they pass (#164)](plans/phase-83-watch.md) | v0.45.0 |
| 84 | [merge queue health reads its windows four at a time (#162)](plans/phase-84-health-parallel.md) | v0.46.1 |
| 85 | no phase: swept by phase 95, which read 83 to 99 | none |
| 86 | [a watched pull request merges itself once its checks pass (#165)](plans/phase-86-watch-merge.md) | v0.46.0 |
| 87 | [a loading screen while k9s starts (#175)](plans/phase-87-k9s-splash.md) | v0.47.1 |
| 88 | [sync an environment that is behind main from the Deployed column (#174)](plans/phase-88-argocd-sync.md) | v0.47.0 |
| 89 | [merge queue health totals as a tree, with an Insights section for flaky kicks (#168)](plans/phase-89-health-insights.md) | v0.48.1 |
| 90 | no phase: swept by phase 95, which read 83 to 99 | none |
| 91 | [how long each environment has been behind, and how far production trails staging (#176)](plans/phase-91-gap-to-staging.md) | v0.48.0 |
| 92 | [a Deployed card says when its environment is rolling out (#182)](plans/phase-92-rollout-progress.md) | v0.50.0 |
| 93 | [copy the changes an environment is missing, ready to paste in Slack (#183)](plans/phase-93-copy-missing.md) | v0.49.0 |
| 94 | [merge queue health remembers months that have ended (#207)](plans/phase-94-health-cache.md) | v0.51.0 |
| 95 | [the sweep of phases 83 to 99 (#219)](plans/phase-95-sweep.md) | none |
| 96 | [the merge queue health chart says what its bars count, and switches to a rate (#158)](plans/phase-96-health-chart-rate.md) | v0.52.0 |
| 97 | [the help is a centred box of grouped keys that explains the card glyphs (#222)](plans/phase-97-grouped-help.md) | v0.53.0 |
| 98 | [one key quiets the screen down to titles and failures (#230)](plans/phase-98-zen.md) | v0.54.0 |
| 99 | [watching a pull request no longer ends early, waits forever or misreports (#198)](plans/phase-99-watch-gaps.md) | v0.54.3 |
| 100 | [My PRs counts every pull request and loads more at the end of the list (#259)](plans/phase-100-prs-paging.md) | v0.55.0 |
| 101 | [merge queue health shows the last 3 months instead of the calendar quarter (#264)](plans/phase-101-last-3-months.md) | v0.56.0 |
| 102 | [zoom shows the details beside the column on a wide terminal](plans/phase-102-zoom-side-details.md) | v0.56.3 |
| 103 | [`l` in a Deployed environment's popup logs in to Teleport again](plans/phase-103-tsh-login.md) | v0.57.0 |
| 104 | [each column title starts with its own icon under Nerd Font icons (#272)](plans/phase-104-title-icons.md) | v0.57.1 |
| 105 | [a memory chart for a Deployed environment](plans/phase-105-memory-chart.md) | v0.58.0 |
| 106 | [the memory chart reads New Relic through NerdGraph](plans/phase-106-nerdgraph.md) | v0.58.1 |
| 107 | [the chart popup shows CPU as well as memory (#277)](plans/phase-107-cpu-chart.md) | v0.59.0 |
| 108 | [the chart popup's legend lists only the pods running now (#279)](plans/phase-108-legend-running.md) | v0.60.0 |
| 109 | [the chart popup shows when each pod ran, grouped by deploy (#280)](plans/phase-109-pod-timeline.md) | v0.61.0 |
| 110 | [the details pane shows each pod's current CPU and memory use (#282)](plans/phase-110-pod-usage.md) | v0.62.0 |
| 111 | [a Deployed card warns when an environment runs hot on CPU or memory (#283)](plans/phase-111-hot-card.md) | v0.63.0 |
| 112 | [pull request details show the base branch and the pull request stacked under (#295)](plans/phase-112-base-branch.md) | v0.64.0 |
| 113 | [pull request details name who approved the pull request (#297)](plans/phase-113-approvers.md) | v0.65.0 |
| 114 | [apply one action to several pull requests at once (#300)](plans/phase-114-batch-actions.md) | |

## Backlog (discussed at the sweeps and retros)

- `argocd-git` and `github-deployments` fetchers; `argocd` CLI fetcher.
- The Merge queue refreshes every tab on the first `[[repo]]`'s `refresh_secs`
  (`spawn_queue_fetcher` takes one interval); Main builds already follows each repository's.
- More `S` actions: reopen if the query ever lists closed pull requests.
- Confirm on a real queue whether `i` (move to the front) works on an entry already queued or
  GitHub refuses it (phase 76 could not send a write); drop the offer if it is always refused.
- Merge follow-ups from the phase 20 review: `merge_method` per `[[repo]]` (#112) (one global value cannot
  serve a squash-only and a merge-commit-only repo at once); a write result that lands while the other prompt is open is
  hidden by that prompt (the failure half is done in phase 39: a failure stays on its card; a
  success is still hidden). Done: widths are measured in terminal cells, not characters (#111,
  phase 64).
- A merge sent from one My PRs tab whose result lands after the user switched tabs is recorded
  against the tab now shown (`src/app/actions/merge.rs`, `land()`): that tab's refresh lifts the
  "waiting for My PRs to catch up" guard while the first tab still shows the stale pull request.
- Follow one PR across columns: `f` on a PR highlights its sha/number in queue, builds, deployed.
- Desktop/tmux notification on queue state change or main build failure (tmux-agents `watch` pattern).
- Native GitHub client if `gh` latency becomes a problem (measure first; each call ~0.3–1 s).
- `ship.sh` refuses to commit when the working tree changed after its gates started, so an edit
  made during a ship cannot land ungated (sweep of phase 60: phases 62 and 68).
- Parallel phases stop colliding on `PLAN.md` and `plans/metrics.md`: rows a phase never edits
  after its own, or one file per row (sweep of phase 60: phases 47, 54, 59 and every merge).
- Enforce "no code comments" with a test like `tests/dead_code.rs`, once the owner decides
  whether `///` and `//!` docs count and what becomes of the comments already in `src/` and
  `tests/` (#125, phase 60).
- Tab labels stay distinct and on screen: a long custom title no longer pushes later columns off
  the narrow layout's bar, and two `[[repo]]` with the same short name no longer draw identical
  tabs (sweep of phase 60: phases 41 and 42).
- Trim `.github/AGENTS.md` and the per-directory `AGENTS.md` files the way phase 60 trimmed the
  root one: an inventory first, history to `plans/`, facts that restate the code cut (#125).
- The sweep skill and "Known limits" agree on what a lasting decline becomes: the skill says one
  may belong there, root `AGENTS.md` admits only a declined review finding (phase 60).
- The `StageView` defaults that assume one tab (`active_tab` 0, a no-op `select_tab`, `runs_in`
  returning the shown runs) become required methods, so a stage that gains tabs cannot inherit
  them, `set_filter` takes a filter, never `None`, and the follow-up refresh of a merge, update
  or status change (and the `follow_up_prs` timer) asks for the tab the write was made in, not
  the one active when its result arrives or the timer fires (sweep of phase 70: phases 66 and 69).
- One test that draws each view at every width from the narrowest up and fails on any overflow or
  lost mark: widths broke three times in phases 102 and 104 despite the widths table.
