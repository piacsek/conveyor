# scripts

What each script does, and how the scrub check, the gates, the dev install and `scripts/ship.sh` behave.
The root `AGENTS.md` keeps only the gates list and the rules; the detail lives here.

## Layout

```
scripts/gates.sh              the quality gates, one run at a time across the worktrees; fails loudly, never pipe it through tail
scripts/gates-lock.sh         sourced, not run: the gates lock `scripts/gates.sh` takes, and `scripts/ship.sh --full` holds across its gates and its dev install
scripts/docs-only.sh          exit 0 with the reason when `scripts/gates.sh` may leave out every test but the ones that read Markdown, else 1
scripts/scrub-check.sh        denylist grep over what a commit would take (see "The scrub check")
scripts/dev-install.sh        release build symlinked as `conveyor-dev` in the user's bin directory
scripts/ship.sh               fmt, stage, scrub, commit, scrub of the outgoing commits and branch name, push; the first push opens the draft PR; `--full` runs the gates and the dev install (unless skippable) first
scripts/dev-install-skippable.sh  exit 0 with the reason when `scripts/ship.sh --full` may leave `conveyor-dev` alone, else 1 with what needs the install
scripts/script-tests-skippable.sh exit 0 with the reason when `scripts/gates.sh` may leave out the `scripts` test target, else 1 with the first path that needs it
scripts/feeds-binary.sh       reads paths on stdin, prints the ones that feed the binary; the one list of what does not
scripts/flake-inputs.sh       reads NUL-separated paths on stdin, prints the ones the flake build reads; the one list of what the `flake` job builds for
scripts/flake-build-needed.sh `<base>`: the `paths` job of `.github/workflows/ci.yml`; `build=true` when a flake input changed or nothing can be decided
scripts/flake-ok.sh           `<paths result> <build> <flake result>`: the `flake-ok` gate of `.github/workflows/ci.yml`
scripts/fragments.sh          sourced, not run: reads the pending fragments and refuses a malformed or repeated one
scripts/version-check.sh      `<base> <head>`: the `version` job of `.github/workflows/version.yml`; reads the head as git objects, runs nothing from it
scripts/next-version.sh       prints the version the pending fragments ask for, nothing when none is pending
scripts/release-commit.sh     `<version>`: writes the release into `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`; commits nothing
scripts/release-rewrite.sh    sourced, not run: the release rewrite both `scripts/release-commit.sh` and `scripts/version-check.sh` use
scripts/releases.sh           sourced, not run: the state of a tag's release, and the newest complete release above a version
scripts/release-unfinished.sh `<tag>`: whether `build` and `publish` still have work, so a rerun never rebuilds a published release
scripts/previous-tag.sh       `<tag>`: the highest `vX.Y.Z` tag below it, which `publish` names for the generated notes
scripts/release-tag.sh        the `tag` job of `.github/workflows/release.yml`: resume an unfinished tag, else tag what is pending, else nothing
scripts/homebrew-formula.sh   prints the tap formula for a released version
scripts/formula-version.sh    the `tap` job's decision; never a version below the formula's
scripts/stable-version.sh     the `stable-build` and `stable` jobs' decision: the release the `stable` branch moves to
scripts/sweep-report.sh       `[<first phase>]`: the sweep's data from `plans/`, as Markdown; counts and groups, judges nothing
scripts/sweep-issue.sh        the `issue` job of `.github/workflows/sweep.yml`: opens "Sweep due before phase N" once the next phase is a multiple of 5
scripts/screenshots.sh        `[--only <name>]... [out-dir]`: renders docs/details.png and one `shoot` per extra view from `conveyor --demo`, or only the named ones; how: src/ui/AGENTS.md
scripts/test-speed.py         `<junit.xml>...`: the `test-speed` job of `.github/workflows/ci.yml`; prints an SVG of the 15 slowest tests and the count and sum of all
scripts/truecolor.py          converts the ANSI colours of a capture for scripts/screenshots.sh, reverse and strike kept
scripts/svg-cells.py          `<svg> <advance in em>`: moves freeze's background cells onto the font's advance, and fits braille runs to it, for scripts/screenshots.sh
scripts/demo.sh               records docs/demo.gif from scripts/demo.tape
```

## The root files outside `src/`

```
CHANGELOG.md                  the changelog the binary bundles (`include_str!`); only its `# Changelog` heading on `main`, each release commit writes the full file
CLAUDE.md                     a symlink to `AGENTS.md`, for tools that read only that name
rust-toolchain.toml           the one Rust version (rustfmt and clippy with it) that local gates and CI run; see Gates, ship and install
flake.nix, flake.lock         the Nix flake: the binary built from `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` and `src/` with the Rust `rust-toolchain.toml` names, through the locked `rust-overlay`, without the components it lists (rustfmt, clippy); feeds the binary
```

## The scrub check

`scripts/ship.sh` runs `scripts/scrub-check.sh` against the local denylist at
`~/.config/conveyor-dev/denylist` (or the file `CONVEYOR_DENYLIST` names) three times, four
with `--full`: as the first gate (`--full` only) and between `git add -A` and `git commit`, over
the contents and the paths of the index and of the working tree's files that are not ignored;
between `git commit` and
`git push` (`--outgoing`), over the branch name and, for every commit no remote has yet, its
message, the paths it adds or keeps and the lines it adds (a symlink's target and a merge's
conflict resolution included), never a removed line or a deleted path, so a branch can remove a
term `main` still holds. Each match says which of the four (message, path, added line, branch
name) it was in and names its commit. Then, when the branch has no pull request yet, `--title`
reads the title `ship.sh` would open it under, the first line of its message, on stdin; a title
match says `title`. `tests/scripts/scrub_check.rs` pins each case.

- A refused push leaves the commit local: `git reset --soft HEAD~1`, fix what is named
  (`git branch -m` for the branch name), ship again; an earlier commit is rewritten by hand.
- A refused merge is kept and fixed with `git commit --amend`: with nothing staged and commits
  no remote has, `ship.sh` pushes them without a new commit, under the title of the message it
  is given.
- A refused title pushes nothing and opens no pull request: ship again with another message.
- The list is kept outside the repo on purpose, so CI does not enforce it. The check is skipped
  only where the default path is confirmed absent (the nearest existing path above it is a
  directory it can search). It fails instead, in both modes, when the path is there but is not
  a readable file, when its absence cannot be confirmed, when `CONVEYOR_DENYLIST` names one that
  is not, when the list is empty, when a line of it is blank, starts or ends with whitespace (a
  space, a tab, a carriage return, a vertical tab or a form feed), or holds a byte-order mark, a
  no-break space or a zero-width character (it names the line and why: a blank line matches
  every line, and the others miss the term wherever the hidden character does not also stand
  beside it; other non-ASCII, an accented letter say, is accepted), or when `git grep` or
  `git log` cannot run. `tests/scripts/scrub_list.rs` pins the list checks.
- It does not read the contents of binary files, the author and committer of a commit, the PR
  body, or anything pushed without `ship.sh`.

## Gates, ship and install

Gates, wrapped by `scripts/gates.sh`, which `scripts/ship.sh --full` runs and anyone may run by
hand; the required `check` job of CI runs all but the scrub on every pull request and is the gate
before ready and merge:

```
scripts/scrub-check.sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run --config-file .github/nextest.toml
cargo test --doc
cargo nextest run --config-file .github/nextest.toml --test e2e --run-ignored all
```

The tests run under cargo-nextest, as in CI: one pool across every test binary, a line per test
as it finishes, a summary naming every failure, each test in a process of its own, and the same
`.github/nextest.toml`. `gates.sh` checks for it first and, without it, exits 1 with
`cargo-nextest is not installed (cargo install cargo-nextest --locked)`; it never falls back to
`cargo test`. nextest runs no doctests, so `cargo test --doc` follows it on every path that runs
more than the Markdown tests. With tmux installed, the `#[ignore]` end-to-end tests of
`tests/e2e/` run last, in a run of their own, which `.github/nextest.toml` holds to 2 threads;
without tmux `gates.sh` prints `==> skipping the ignored e2e tests: tmux is not installed (brew
install tmux); CI runs them`.

The gates and CI run the same Rust: `rust-toolchain.toml` pins it for every `cargo` that
rustup provides, and the workflows install the same version. A toolchain bump is one pull
request that changes the channel there, the `toolchain:` of `ci.yml` and `release.yml` (and, for new components, their `components:`),
`rust-version` in `Cargo.toml` (its `major.minor`), and the locked `rust-overlay` in
`flake.lock`, updated without Nix on the host by:

```bash
docker run --rm -v "$PWD":/src -w /src nixos/nix sh -c "git config --global --add safe.directory /src; nix --extra-experimental-features 'nix-command flakes' flake update rust-overlay"
```

`tests/toolchain.rs` fails while any of the first four differs, and the `version` check refuses
a channel change that keeps the locked `rust-overlay` revision, so the update must actually move
it: on a day the overlay has not moved since the lock, the check refuses the bump until it does
(the overlay commits about daily).
The `tag` job of `release.yml` stays on the runner image's `stable` on purpose (why: `.github/AGENTS.md`).
The Nix flake reads the same file: `fromRustupToolchainFile ./rust-toolchain.toml` from its
locked `rust-overlay`, so `flake.nix` names no version and a bump needs no hash, but the overlay
only knows the Rust releases up to its locked commit, hence the lock update in every bump.
`tests/toolchain.rs` fails while `flake.nix` stops reading the file, stops leaving out its
`components` (`.override { extensions = [ ]; }`: the build never runs rustfmt or clippy) or names
any Rust version itself, or the file loses `profile = "minimal"` (the default profile's `rust-docs` slows the
macOS `flake` job).

Outside CI (`CI` unset), `gates.sh` runs one at a time per repository, so two ships on one
machine queue instead of loading each other's tests. Before its first gate it takes a lock
(`scripts/gates-lock.sh`) that every worktree shares: a symlink `conveyor-gates.lock` in the git
common directory (`git rev-parse --git-common-dir`), made with `ln -sn`, which fails when the
link exists, its target the holder's pid and its worktree. It removes the link when it exits:
passed, failed, or on a hangup, an interrupt or a termination. A second run prints
`==> waiting for the gates of pid <pid> in <worktree> to finish` once per holder, checks again
every second by default, and gives up after 30 minutes with
`gates: gave up after 1800 s waiting for ...` and exit 1; `CONVEYOR_GATES_WAIT` sets that bound
in seconds, and `CONVEYOR_GATES_POLL` the time between checks (`0.1` allowed); a value of
either that is not a number of seconds is refused before the first gate. A holder whose pid no
longer runs, is the run's own pid, or now runs a command that names neither `gates.sh` nor `ship.sh`
(`ps -ww -p <pid> -o command=`; a `ps` that fails counts as running), as a run killed with
SIGKILL leaves, is taken over with
`==> taking over the gates lock of pid <pid> in <worktree>, whose gates no longer run`, through
a guard link `conveyor-gates.lock.takeover-<pid>` so two waiters never both take one stale lock.
Run `gates.sh` and `ship.sh` under their own names (not through a renamed copy or `bash -c` text that hides them): the lock trusts a live holder only while its command line names one of them.
A lock it cannot read (a regular file or a directory at that path) is waited for like a held
one, and the give-up line names the `rm` or `rmdir` that clears it. Outside a repository, or
when the common directory cannot be written, it takes no lock and says so in one line; the
uncontended path prints nothing. `ship.sh --full` takes the same lock after its `cargo fmt` and
holds it across `gates.sh` and `dev-install.sh`, so the next run never starts its tests beside a
release build (a ship without `--full` runs no test and takes no lock); it exports `CONVEYOR_GATES_HELD`, its pid and worktree, and `gates.sh` takes no
lock of its own only while that names its parent pid and the link still names it. A worktree
branched before the lock reached `main` runs gates that neither take nor respect it, so it
merges `origin/main` before its next ship.

Outside CI, a docs-only branch skips most gates: when `scripts/docs-only.sh` finds that every
path between the merge base with `origin/main` and the working tree, untracked files included,
is a `.md` file that does not feed the binary (`scripts/feeds-binary.sh`) and is outside
`changes/` (the fragments) and `.github/` (the script tests read its pull request template),
`gates.sh` runs the scrub check, `cargo fmt --check` and the targets that read this
repository's Markdown (`--test readme --test plans --test agents_size --test layout`), prints
`==> skipping the tests: <reason>; CI runs them`, and skips clippy and every other test. A path
ending in `.md` counts whatever it is, so a `CLAUDE.md` symlink does. No change, no repository,
no `origin/main` or no merge base runs everything. A test that starts reading another Markdown
file of this repository joins that list in `gates.sh`.

Otherwise, outside CI, `gates.sh` leaves out the slow `scripts` test target (`tests/scripts/`)
when `scripts/script-tests-skippable.sh` finds nothing between the merge base with
`origin/main` and the working tree, untracked files included, on the paths those tests read
from this repository (the list is in the script); it then runs
`cargo nextest run --lib --bins` with a `--test` for every other target (but `e2e` when tmux is
installed, since its own step runs it) and prints
`==> skipping the script tests: <reason>; CI runs them`. No repository, no `origin/main` or no
merge base runs everything. The skip is safe only because the `check` job of `ci.yml` runs the
tests itself, not `gates.sh`, and `check` is required to merge into `main`. A script test that
starts reading another path of this repository puts that path on the list in the script. The
script tests need `jq` on `PATH`, as `version-check.sh` and `release-commit.sh` do (recent macOS
ships it as `/usr/bin/jq`, the GitHub runners carry it). How they stand in for `cargo` and `gh`
is in `tests/AGENTS.md`.

Ship with `scripts/ship.sh "<message>"`: `cargo fmt`, stage, scrub, commit, scrub the outgoing
commits, push, all under `set -e`, refusing to run on `main`, opening the draft PR on the first
push of a branch (title: the first line of `<message>`, scrubbed first; body:
`.github/pull_request_template.md`, or empty when that file is missing). It runs neither the
gates nor the dev install, since on a machine shared with other worktrees they took minutes and
failed on timing tests the branch never touched; the scrubs stay because CI cannot run them, and
the required `check` job tests the push. `scripts/ship.sh --full "<message>"` runs the gates lock,
`gates.sh` and `dev-install.sh` (unless skipped, see Install) after `cargo fmt`, as every ship
did before #163. Every `git` call whose output a person reads runs with `--no-pager`, so a ship or a scrub on a terminal never stops in a pager.

- Do not hand-roll the chain: the interactive shell here is zsh, where `PIPESTATUS` is
  undefined and `test "" -eq 0` is true, so a `gates.sh | grep` guard passes a failure.
- Run the wrapper, not the commands, and never pipe `gates.sh` or `ship.sh` (through `tail`,
  `grep` or anything else): the pipe hides a failing gate. To keep the output, redirect it to a
  log file named for the branch. Chaining the gates with `&&` and then `;` before
  `git commit` lets a failure through the same way.
- Do not touch the worktree while a ship runs: `ship.sh` stages with `git add -A` after its
  `cargo fmt` (and its gates, with `--full`), so an edit made meanwhile is committed unchecked.
- A red `check` is fixed like a failed gate: read the failure, fix it on the branch, ship
  again; a failure in a test the branch does not touch gets one rerun first.

Install: `scripts/dev-install.sh` builds the release binary and symlinks it as
`~/.local/bin/conveyor-dev`; `conveyor` on PATH is always the Homebrew release. Never
`cargo install` the crate into a PATH dir. Run it (or ship with `--full`) before trying a
branch that changed what the binary is built from in `conveyor-dev`.

`ship.sh --full` skips the install, printing `skipping dev-install: <reason>`, only when both hold
(`scripts/dev-install-skippable.sh`): `conveyor-dev` resolves to another worktree's build, and
nothing between the merge base with `origin/main` and the working tree, untracked files
included, feeds the binary. `scripts/feeds-binary.sh` is the one definition of "feeds the
binary": a path it does not list as outside (docs, tests, plans, scripts, CI, guidelines and the
like) feeds it, and a missing or dangling `conveyor-dev`, or no `origin/main`, installs too. So
a branch of docs, tests, scripts or CI never takes `conveyor-dev` over. Once `conveyor-dev` is
this worktree's build every `--full` ship runs `dev-install.sh`: cargo's freshness check makes it cheap
when nothing changed, and it rebuilds after a merge of `main` that no diff of the commit would
show. Embedding a file from a directory `scripts/feeds-binary.sh` lists into the binary means taking
that directory off the list in the script.
