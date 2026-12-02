# Working agreements

How work runs from plan to release: the autonomous flow, review, metrics, merging. The root
`AGENTS.md` keeps the hard rules; read this file in full before working autonomously, reviewing,
merging or releasing, or when the sweep skill or the orchestrator says to.

All guidelines live in `AGENTS.md` files and in `docs/process.md` and `docs/known-limits.md`,
versioned with the code: the root `AGENTS.md` for the rules that always hold, this file for the
working agreements, one `AGENTS.md` per directory for that directory's facts. Nothing binding
lives only in an agent's private memory. When the user says "update the guidelines", edit the
`AGENTS.md` nearest the code the guideline is about; a new working agreement goes here, and into
the root only when it must hold on every turn.

- **"Work autonomously" means the whole road to a release, without pausing**, not even for
  the retro: its outcome is written into the phase's plan file in step 4 and the user reads it there. When the user
  says it (or "autonomous", "march towards release"), assume this flow and ask only when a
  decision is genuinely theirs:
  1. Plan in `plans/phase-N-<topic>.md` (next free N in `PLAN.md`), in a fresh worktree, with
     its row in `PLAN.md` and in `plans/metrics.md`. When N is a multiple of 5, the phase opens
     with the sweep (see "The sweep"). The first ship also backfills the previous rows of
     `plans/metrics.md` (see "Time and tokens").
  2. `/my-tdd autonomous`: one task per red-green-refactor cycle, each shipped with
     `scripts/ship.sh` (gates, dev install, commit, push, draft PR on the first push).
  3. `/pr-review` the PR (see "Review before ready": what counts as must or should, when to
     redesign, where the reviewer runs the gates, who fixes). Fix every must and should
     finding, TDD like any change, ship once per round, and review again. Minor findings are
     fixed when cheap, else listed in the PR body. The loop ends only on a round with no must/should findings, and that
     round is **unprimed**: the reviewers get the PR, the repo and this file, never the list
     of earlier findings or what was decided about them. Never post the review on the PR.
  4. The plan file's `## Outcome` and `## Hurdles` are filled, its `plans/metrics.md` row
     holds what is known by now (see "Time and tokens"), and, when the branch feeds the binary,
     its fragment `changes/<branch>.md` is on it (no version bump, no `CHANGELOG.md` edit). Re-read the PR title and body, fix what
     went stale, `gh pr ready`, wait for CI green.
  5. Squash-merge, the only method `main` allows. Watch the `release` run the
     merge starts to green; with a fragment, check the release holds the six assets and the
     tap formula names the new version (see "Releasing, in full" below). Never tag by hand.
  6. Remove the worktree and report what shipped, with the release link and the times the
     branch could not record (see "Time and tokens").
  Stop and ask instead of proceeding when: a gate fails for a reason the change did not
  cause, CI fails twice on the same step, a review finding needs a product decision, or the
  next step would force-push, push to `main` or delete a release.
- **`gaswtr` means "go, autonomously, sub-agent/worktree till release".** When the owner writes
  it, it approves the plan or request just discussed and asks for the flow of the bullet above:
  a sub-agent builds it in its own worktree off `origin/main` while the main session
  orchestrates and reviews, through to the release (or to the merge, for a branch that feeds
  nothing into the binary), and the worktree is removed at the end. One word replaces a
  paragraph the owner would otherwise retype for every phase.
- **Cadence.** Outside the autonomous flow above, work runs under `/my-tdd autonomous`: one branch per phase (`phase-N-<topic>`),
  one commit per task through `scripts/ship.sh` (the fixes of a review round are the exception:
  one commit per round, see "Review before ready"), no pause between tasks, a pause only for the
  end-of-phase retro. Retro outcomes go to the plan file (`## Outcome` for facts and decisions,
  `## Hurdles` for what got in the way), its `plans/metrics.md` row, and here (rules).
- **Hurdles.** From phase 40, every plan file ends with `## Hurdles`: one bullet per thing that
  got in the way, `` - `<tag>` <what happened> → <where it went> ``. The tag is one of
  `review-loop`, `ci`, `tooling`, `test-seam`, `process`, `api-shape`, `design`; where it went
  is `code`, `backlog`, `known limit`, `none` or `` rule in `<path>` `` (a file that exists).
  A phase with nothing to say writes `- none recorded`. `tests/plans.rs` fails on any other shape.
- **The sweep.** A phase whose number is a multiple of 5 starts with a sweep before its own
  plan: read the `## Hurdles` of every phase since the last sweep and `plans/metrics.md`, and
  look for a tag that keeps coming back, a `→ none` that happened twice, and the review rounds
  and tokens drifting up. Each finding becomes a rule in the nearest `AGENTS.md`, a backlog
  item or an issue, or is declined with its reason; the sweep's outcome is the `### Sweep`
  section that opens that phase's `## Outcome` (from phase 60, `tests/plans.rs` fails without it).
  The retrospective checkpoints of `plans/original-plan.md` are its starting list.
  Its `### Sweep` opens with `Phases A to B`, the range it read; the next sweep reads from B + 1,
  and the sweep phase's own `## Hurdles` with it. A multiple of 5 that a sweep already read past
  gets no phase, and its `PLAN.md` row says which sweep covered it.
  `scripts/sweep-report.sh [<first phase>]` gathers the data (hurdles counted and grouped by tag,
  every `→ none`, the metrics rows and their empty cells). With no argument it starts at the
  phase after the last sweep phase's number, not at B + 1, so until #145 lands a sweep passes
  B + 1 as `<first phase>`;
  the `sweep` workflow opens an issue "Sweep due before phase N" with that report once phase N−1
  is on `main`. The report only counts: telling that two hurdles are the same problem, and what
  becomes of each, is the sweep's judgment, which the `sweep` skill (`/sweep`) walks through.
- **Time and tokens.** Every phase from 53 has one row in `plans/metrics.md`, written with the
  outcome, so it is on the branch before `gh pr ready`; its Notes cell carries what a number
  needs to be read right (a session shared between phases, a running total).
  The orchestrator (the main session) owns the numbers and hands them to the builder to write:
  the builder cannot see the reviewers' usage. It records only what is known by then:
  - Time: build start (the worktree's creation, the oldest entry of `git reflog show
    --date=iso <branch>`, its last line), draft PR opened, the end of the clean review
    round, the wall time from start to that end, and the number of review rounds. Absolute
    times with a timezone (`2026-11-17 04:56Z`), never "about an hour". Start is when the build
    begins, so the worktree is created then; when it already existed (a plan written ahead),
    Start is the orchestrator's time of the hand-off and the Notes say so. Every wait on the
    owner goes into the Notes with its span, from the question to the answer.
  - Tokens: one figure per agent (builder, each reviewer, the orchestrator), each marked
    measured or estimated with its source; what nobody can read is `unknown`, never a guess. A
    sub-agent's completion notice carries `subagent_tokens`, its running total so far (whether
    cached input counts like fresh input is not known), which the orchestrator copies from that
    agent's last notice; when the agent ran again after a hand-back (a builder fixing a round),
    the counter may have restarted, so the orchestrator copies the last notice of each run, in
    order, marks a restart it knows of, and never sums them or presents them as one running
    total. The Codex reviewer and the orchestrator's own session report none from the inside.
  - After the merge: a branch cannot record its own ready, merge or release, so its row leaves
    those cells empty, the report of step 6 gives them, and the first ship of the next phase
    writes them into every row still missing them. Both read them from GitHub (`gh api
    repos/<owner>/<repo>/issues/<N>/timeline --jq
    '.[]|select(.event=="ready_for_review").created_at'`, `gh pr view <N> --json mergedAt`,
    `gh release view <tag> --json publishedAt`), and the total from build start to release, or
    to merge with "no release" for a branch that feeds nothing into the binary.
- **One worktree per branch, by default.** Start every phase or fix in its own worktree off
  `origin/main`: `git worktree add -b <branch> .claude/worktrees/<branch> origin/main`, then
  `git branch --unset-upstream` so the first `ship.sh` push creates `origin/<branch>` instead of
  tracking `main`. Work, gates and ships run from inside it; the main checkout stays on its own
  branch, so two phases (and two agent sessions) never share an index or a `target/`.
  `.claude/worktrees/` is gitignored. Each worktree builds its own `target/` from cold the first
  time. `conveyor-dev` points at the worktree that last ran `dev-install.sh`, so re-run it in the
  worktree you are testing. Remove the worktree (`git worktree remove`) once its PR is merged.
  Agents that share a scratch directory put their branch in the name of every file they write
  there (a log, a PR body). Wait on your own ship by its process or its log, never by a
  `pgrep -f scripts/ship.sh`, which matches the ships of every other worktree too.
- **TDD is never skipped.** Every change to `src/` starts with a failing test, run and seen
  red, before the production code is touched; then the smallest change that goes green, then
  refactor. This holds for one-line fixes, security patches, patch releases and "obvious"
  changes alike. Writing the test and the fix in the same edit is not TDD, even when the test
  is then backed out to prove it fails. Show the red run in the update.
- **Draft PR first.** The first ship on a branch opens the draft PR assigned to the user,
  with the commit subject as its title and `.github/pull_request_template.md` as its body;
  every later commit lands on that PR. The subject is a starting point: before review, rewrite
  the title in plain language that says what the change does for whoever uses it, and fill the
  body. `## Summary` holds at most 3 sentences, split across 2 lines with a blank line between
  them; `## Changes` holds the rest. Before merging, re-read the PR title and body and fix
  what went stale without rewording the user's edits.
- **Screenshots in PRs.** A PR with a visible change embeds a screenshot that shows that
  change in its body, as a commit-pinned `raw.githubusercontent.com` URL. A change to the main
  interface goes into `docs/details.png` (see `docs/AGENTS.md`); for a view that one cannot
  show (another pane, a dialog, a narrow width, a key pressed), add a `shoot` line to
  `scripts/screenshots.sh` for it, commit the image under `docs/` and embed it too. Before
  `gh pr ready`, rerun `scripts/screenshots.sh` (and `scripts/demo.sh` when what the recording
  shows changed); when an image changed, commit it and pin its
  URL to that commit.
- **Diagrams in PRs.** A PR that reorganizes the codebase or introduces a new flow carries a
  Mermaid diagram in its body, in a fenced `mermaid` block that GitHub renders. Show the
  shape of the change: the modules and what moved between them, or the steps of the flow and
  who calls whom. For a reorganization, a before and an after. Keep each diagram small enough
  to read without scrolling, and leave it out when the change has no structure to draw.
- **Review before ready.** Marking a PR ready for review means running the
  [`/pr-review`](https://github.com/piacsek/dotfiles/blob/main/.claude/skills/pr-review/SKILL.md)
  skill on the PR first, and acting on what it finds. It runs a Claude and a Codex reviewer
  over the diff and merges their findings; run it from the main session, because the skill
  launches Codex there. Give both reviewers the intent of the change, point them at the root `AGENTS.md`
  and tell them to read `docs/known-limits.md` before reporting, have the Claude reviewer run `scripts/gates.sh` itself rather than trust the claim
  that the gates pass, and forbid edits, commits, and any write to GitHub or call to the
  clusters. When the skill asks whether to post the review on the PR, answer no.
  `gh pr ready` comes after the findings are addressed, not before.
  - **Severity by reachability.** A finding is must or should only when the user hits it while
    using conveyor, the release pipeline hits it in normal operation, or a pull request could
    execute code or reach a token or secret. A bypass that needs a deliberately forged file,
    which the owner would still have to merge, is minor: fixed when cheap, else listed in the
    PR body. The reviewers are given this definition.
  - **Two strikes, then redesign.** When a second round finds another hole in the same
    mechanism, stop patching it: step back and pick a simpler design that removes the class of
    finding, and ask the user when that changes behaviour.
  - **The gates run beside the branch, not in it.** The Claude reviewer runs
    `scripts/gates.sh` in its own detached worktree of the PR head (`git worktree add --detach
    <path> <sha>`, removed afterwards), never in the branch's worktree, so fixes do not wait
    for its run.
  - **Fixes go back to the builder.** The fixes of a round go to the agent that built the
    branch, with its context intact, not to a fresh one, and land as one `ship.sh` per round
    of findings rather than one per finding: the review-round exception to "one commit per
    task". Each fix that touches `src/` still starts from a failing test.
  - **Minor findings after the clean round.** They may be fixed without another round: one
    ship, each `src/` fix from a failing test, and the orchestrator checks the diff against the
    findings and says so in the metrics Notes; a fix that does more than its finding asks opens
    a new, unprimed round.
- **Merging and releasing.** Squash-merge the phase PR into `main` when CI is green, then
  watch the `release` run the merge starts (see "Releasing, in full" below): no bump, no `CHANGELOG.md` edit,
  no tag by hand. Squash is the only merge method the repository and the `main` ruleset allow
  (see `.github/AGENTS.md`). The squash commit on `main` takes GitHub's
  default here: the pull request title followed by `(#N)` (a pull request of a single commit
  gets that commit's subject instead), with the per-task commit messages listed in its body;
  the per-task commits stay readable on the pull request. Never push to `main` directly except the very first bootstrap commit of an empty
  repository, and never force-push.
- **Catching up with `main` on a pushed branch is a merge, not a rebase.** A rebase rewrites
  the pushed commits and the next `scripts/ship.sh` push is refused; the no-force-push rule
  then leaves only `git reset --hard origin/<branch>`, `git merge origin/main` and a
  cherry-pick of the new work. The squash into `main` leaves the merge commit behind anyway.
  Squash is the only merge method partly for this reason: a rebase-merge, which replays the
  branch's own commits and drops its merge commits, could land a tree the `version` check never
  judged.
- **Two binaries.** `conveyor` on PATH is the Homebrew release; `conveyor-dev` is a working
  tree (`scripts/dev-install.sh`). Never `cargo install` the crate into a PATH directory. A build from a working tree (`conveyor-dev`, CI) reads `v0.0.0` in the footer and in
  `--version`, and its `c` pane shows the changelog as frozen on `main`, not the newest
  release: that is expected, only a release commit carries a real version.
- **Plan before code, plans in the repo.** Each phase starts from a written plan, re-planned
  after the previous retro, with its "Verified facts" checked against live tools before use.
  Plans are versioned here: write each one to its own file under `plans/` (for example
  `plans/phase-5-cards.md`) and commit it with the first ship of the phase, with empty
  `## Outcome` and `## Hurdles` headings at its end that the phase fills before `gh pr ready`.
  Never leave a plan only in an agent's private plan directory or memory. `PLAN.md` stays the
  index of phases and the backlog; `tests/plans.rs` fails while a plan file is not linked from
  it, a phase plan has no `## Outcome`, or a phase from 53 has no `plans/metrics.md` row. A plan that adds
  logic over external state (pod states, check states, merge states, write results) carries a
  table of the states and what the card shows for each, and that table is reviewed before any
  code is written: review rounds otherwise find those states one at a time. A choice only the
  owner can make (a bound, how a state looks) is asked while planning, before the build starts,
  with each option checked against what the screen already draws: one asked during review stops
  the loop until it is answered.

## Releasing, in full

The pipeline picks the version; a pull request never does. `main` carries the constant
`version = "0.0.0"` in `Cargo.toml` and a `CHANGELOG.md` frozen at the last hand-made entry
(v0.24.1); neither is edited by a pull request. The version lives in the `v*` tags.

**A pull request says what kind of change it is in a fragment**, one added file
`changes/<branch>.md` (a branch name holding `/` uses `-`):

```markdown
kind: fix

- Main builds appears much sooner on the first load.
```

- `kind` is `fix` (patch), `feat` (minor) or `internal` (patch). The bullets are the changelog
  text, written for users, one bullet each; an indented line continues a bullet. `internal` is
  for a change nobody can observe in the binary (a refactor, a dependency bump) and may have no
  bullet; a release made only of those reads `- v<version>: internal changes only.`
- **No majors.** No kind produces one; a config-format break is a decision made by hand later.
- **A fragment is required exactly when the pull request touches what feeds the binary**
  (`scripts/feeds-binary.sh`, the same list `ship.sh` uses for the dev install). `flake.nix` and
  `flake.lock` feed the binary on purpose: they decide what a Nix user runs, and only a release
  moves `stable` to them. Such a pull
  request is always released, a refactor as an `internal` patch. One that touches only tests,
  docs, plans, scripts, CI, guidelines (an `AGENTS.md` or a `CLAUDE.md` at any depth) or agent skills (`.claude/`) needs none and releases nothing.
- **`changes/` is add-only.** A fragment is never edited, renamed or deleted once it is on
  `main`: "pending" means "not in the tree of the last tag", so a changed released fragment
  stops every release and a reused name can skip one silently. Put a correction in a new file.
- `tests/scripts/next_version.rs` runs `scripts/next-version.sh` on this repository, so a
  malformed committed fragment fails the gates (it reads `HEAD`, so locally only after the
  commit; CI always sees it). It needs the tags, like `every_released_tag_keeps_its_entry`.

**The `version` check enforces these rules on every pull request into `main`.** It is a required
check, so a pull request it refuses cannot merge. It refuses one that sets the version in
`Cargo.toml` or `Cargo.lock` or leaves either in a shape the release cannot rewrite, changes
`CHANGELOG.md`, edits, deletes or renames a fragment, adds a malformed or repeated one, changes
the Rust channel of `rust-toolchain.toml` without moving the locked `rust-overlay` of
`flake.lock`, or feeds the binary without one, naming the file and what to do instead. The full list, how it reads a
pull request without running it, the release run, and what to do when a run fails or a tag can
never build are under "Releasing internals" in [`.github/AGENTS.md`](../.github/AGENTS.md).

**A revert keeps the fragment.** A pull request that reverts a merged one keeps that pull
request's fragment (GitHub's Revert button deletes it, which the check refuses, since
`changes/` is add-only) and adds a new fragment for the revert itself.

**After a merge**, watch the run (`gh run list --workflow release.yml --limit 3`, then
`gh run watch <id> --exit-status`). For a pull request with a fragment, check that the release
holds the six assets, that the tap formula names the new version, and that `Cargo.toml` on the
`stable` branch (what the Nix flake installs) names it too:

```bash
gh release view --json tagName,assets --jq '.tagName, .assets[].name'
gh api repos/piacsek/homebrew-tap/contents/Formula/conveyor.rb -H 'Accept: application/vnd.github.raw+json'
gh api 'repos/piacsek/conveyor/contents/Cargo.toml?ref=stable' -H 'Accept: application/vnd.github.raw+json'
```

Never push or move `stable` by hand: only the `stable` job of the release run moves it, after
`stable-build` built the flake at the tag.

A cancelled `release` run is normal (merges in quick succession queue up); a red one is not: see
"When a run fails or a job is stuck" under "Releasing internals" in `.github/AGENTS.md`.

Never push a `v*` tag by hand: tags come only from the `tag` job of the release run. Nothing
enforces that for the owner; why no tag ruleset does is in `.github/AGENTS.md`.

Never move or delete a tag that has a release: the next run would rebuild and republish it
and rewrite the tap formula for that old version. If a released version is wrong, release a
fix on top.

Semver: `feat` for a new column, key or config key (minor), `fix` for a fix (patch), `internal` for the rest (patch); no majors for now.

## The skills

```
.claude/skills/sweep/          the `sweep` skill: runs `scripts/sweep-report.sh`, finds repeats and trends, proposes what each becomes, writes `### Sweep` on the user's yes
.claude/skills/adversarial-review/ the `adversarial-review` skill: attack the repository, report what is bad, file the fixes as labelled issues on request; `drive-demo.sh` drives `conveyor --demo` under tmux
```
