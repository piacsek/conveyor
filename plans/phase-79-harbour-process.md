# Phase 79: the development process of harbour, brought back

## Context

Harbour, a sibling project, was scaffolded from conveyor and its development process moved on
since: a root `AGENTS.md` that loads on every turn and holds rules and pointers only, the
working agreements in `docs/process.md`, the review run with Claude Code's built-in
`/code-review`, nextest in the gates and in CI, a lock so two ships on one machine take turns,
a fast path for docs-only branches, a stricter scrub check, job timeouts, test analytics, the
tap job behind an environment, and better skills. Conveyor kept evolving too. This phase merges
harbour's ideas into conveyor in one branch and one pull request, keeping what conveyor already
does its own way (`tests/layout.rs`, the reason-in-one-sentence rule, the jq read of cargo
metadata) and leaving out what belongs to harbour's app (tmux sessions, Neovim, PTYs, the
sidebar).

## Verified facts (2026-12-02, at `25c47d1`)

- The root `AGENTS.md` is 526 lines; its `## Layout` names every file under `src/`.
  `tests/layout.rs` checks that each path the Layout block names exists and that it names more
  than 10.
- `scripts/feeds-binary.sh` lists `AGENTS.md` at any depth as outside the binary, not
  `CLAUDE.md`, so a `CLAUDE.md` symlink feeds the binary on `main`'s list, which the `version`
  check runs: this branch needs a fragment (`kind: internal`).
- `scripts/version-check.sh` refuses any change to `CHANGELOG.md` (`CHANGELOG.md is changed`),
  and the check runs `main`'s copy, so trimming `CHANGELOG.md` cannot happen in the pull
  request that teaches the check to accept the trim (issue #118).
- `scripts/release-commit.sh` already takes the earlier entries from the last tag's
  `CHANGELOG.md`, never from `main`'s.
- The `check` job of `ci.yml` took 69 s on the last run on `main` (2026-11-18), the test step
  about 15 s of it: sharding does not pay here.
- `cargo-nextest` 0.9.152 is installed locally; harbour's CI pins 0.9.144.
- `release.yml`'s `tap` job reads `secrets.TAP_TOKEN` and checks out the tap and this
  repository at the default ref.
- Conveyor's `release-rewrite.sh` reads `cargo metadata` with jq (#136); harbour still parses it
  with awk. Conveyor's stays.

## Tasks

One ship per task.

1. This plan, its `PLAN.md` and `plans/metrics.md` rows, and the backfill of phase 77's ready,
   merge and release cells.
2. Guidelines structure: the root `AGENTS.md` slimmed to rules and pointers, capped by
   `tests/agents_size.rs`; `docs/process.md`, `docs/known-limits.md`, `docs/AGENTS.md`,
   `scripts/AGENTS.md`, `src/AGENTS.md`; `CLAUDE.md` symlinks at the root and in every guided
   directory; `feeds-binary.sh`, `flake-inputs.sh` and the flake's fileset treat `CLAUDE.md`
   like `AGENTS.md`.
3. Review flow: `/code-review high <N>` from the main session, findings rated by reachability,
   `pre_existing` findings, the end of the loop, docs-only branches, the scrub before ready and
   merge, owner-only instructions, the orchestrator reading an added fragment, the PR body read
   back, small product decisions, issue dependencies, a test green on its first run, plan tables
   for outside reads and narrow widths, the orchestrator's context in the metrics.
4. Gates and ship: nextest with `.github/nextest.toml`, `cargo test --doc` apart,
   `scripts/gates-lock.sh`, `scripts/docs-only.sh`, `git --no-pager`, `scrub-check.sh --title`,
   denylist hygiene, pipe readers that read to the end.
5. CI: `timeout-minutes` everywhere, nextest, the Codecov test results upload, the test speed
   chart on GitHub Pages, the flake toolchain without rustfmt and clippy.
6. Release: the `tap` job in the `homebrew-tap` environment at `ref: main`, the `version` check
   accepting a `CHANGELOG.md` trimmed to its heading, the changelog tests ready for it.
7. Skills: `orchestrate-issue-execution-autonomously`, and harbour's changes to
   `adversarial-review` and `sweep`.
8. Issue forms, `CONTRIBUTING.md` and the pull request template.

## What reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| the gates lock in the git common directory | taken | a dead holder is taken over through a guard link | every worktree of the repository |
| the denylist | the scrub skips where its absence is confirmed | read once per run | one per machine |
| `cargo-nextest` on `PATH` | `gates.sh` exits 1 naming the install line | none | none |
| `CODECOV_TOKEN`, GitHub Pages | the upload or the deploy fails without failing the run | none | none |

## Outcome

- Ported all eight tasks: the slim root `AGENTS.md` with `docs/process.md`,
  `docs/known-limits.md` and a guide per directory behind `CLAUDE.md` symlinks; the
  `/code-review` flow; nextest in the gates and in CI with `.github/nextest.toml`; the gates lock;
  the docs-only fast path; `scrub-check.sh --title` and the denylist hygiene; job and upload
  timeouts; Codecov test results; the test speed chart on GitHub Pages; the `tap` job in the
  `homebrew-tap` environment at `ref: main`; the `version` check accepting the `CHANGELOG.md`
  trim; harbour's skills, issue forms, `CONTRIBUTING.md` and pull request template.
- Left out: harbour's two test shards under one `check` (here the test step took about 15 s of a
  69 s `check` in November 2026, so one job stays); harbour's awk read of `cargo metadata`
  (conveyor's jq read of #136 stays); everything about harbour's own app (tmux sessions, Neovim,
  PTYs, the sidebar).
- Upload and deploy of the chart are two jobs because, in harbour, a single job's `deploy-pages`
  did not find the `github-pages` artifact it had just uploaded. The chart lives on Pages only,
  never in the README, and draws its own background so it reads in either colour scheme.
- The gates lock names the holder's pid and worktree only. Round 1 added the holder's start time
  to catch a reused pid; round 2 found `ps -o lstart` prints local time, so two runs in different
  time zones disagreed and a waiter took a live lock. The stamp went, and the reused-pid case
  became a known limit.
- The `CHANGELOG.md` trim of #118 is a follow-up pull request: `main`'s `version` check refuses
  any change to the file, so the trim waits until this branch's check is on `main`. It feeds the
  binary (`include_str!`), so it adds an `internal` fragment, and it adjusts the changelog tests
  that read the real file (`every_released_tag_keeps_its_entry`,
  `c_opens_the_changelog_at_the_newest_release`), since v0.1 to v0.24.1 are tags on commits
  `main` holds.
- Owner steps done: cargo-nextest installed locally, the `homebrew-tap` environment limited to
  `main` with `TAP_TOKEN`, `CODECOV_TOKEN` set, Pages source set to GitHub Actions. Left: delete
  the repository-level `TAP_TOKEN` once a release has updated the tap through the environment.

## Hurdles

- `process` The owner switched this phase from `scripts/ship.sh` to plain git after task 4, to
  iterate faster with CI catching gate failures; `scripts/scrub-check.sh` and its `--outgoing`
  mode still ran by hand before every push, since CI does not run them → none
- `review-loop` The gates lock's takeover took two rounds: a start-time stamp patched the
  reused-pid hole, then broke across time zones; on the second strike the stamp was dropped
  instead of patched → known limit
- `design` The test speed chart was not in the plan's table of outside reads: the chart followed the viewer's
  colour scheme for its text but drew no background, unreadable on Pages with a dark system →
  code
- `ci` `timeout-minutes` first placed at the head of each job broke the tests that pin job
  blocks line by line; it moved to each job's end → code
