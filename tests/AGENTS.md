# tests

What has gone wrong in the tests before, and how the suites are set up to avoid it. Rules and working agreements are in the root `AGENTS.md`.

## Layout

```
tests/cli.rs       runs the real binary; TUI tests drive run() with a TestBackend
tests/e2e/         the `#[ignore]` end-to-end tests: the real binary under tmux, a `gh` shim first on PATH
tests/scripts/     runs the scripts themselves in scratch repositories (below)
tests/support/     the shared builders and helpers; the one place `#[allow(dead_code)]` may sit
tests/readme.rs    the README's shape and its key table
tests/plans.rs     the plan files, their index and their metrics rows
tests/layout.rs    every path the Layout block of a guide names exists
tests/agents_size.rs the root AGENTS.md under its cap, its Layout lines short, a CLAUDE.md beside every guide
tests/toolchain.rs one Rust version everywhere
tests/workflows.rs the `tap` job: the one reader of `TAP_TOKEN`, in the `homebrew-tap` environment, its checkouts on `main`
tests/source_size.rs no Rust file over 700 lines
tests/stage_dispatch.rs no match on a Stage in src/app/ outside src/app/stages/mod.rs
tests/dead_code.rs no unused `pub` item
```

## Testing traps hit so far

- **A test must be able to fail for the bug it names.** Pick data where the wrong behaviour
  gives a different answer: select or filter to a row other than the first (a reset to 0 passes
  otherwise), and assert the whole notice, not a prefix (`contains("copied #1")` matched a row
  hash starting with 1). A red run counts only when it fails on the assertion the test is about, for the
  reason it names; a failure from its data or the terminal width is fixed in the test first, since
  one such red proved nothing in phases 100 and 104.
- **`tests/scripts/screenshots.rs` is `#[ignore]` and returns early** without freeze, Google
  Chrome or the FiraCode Nerd Font, since CI runs ignored tests too and has no freeze; run it
  with `cargo nextest run --test scripts --run-ignored only screenshots`.
- tmux is a test harness, not a dependency: only the `#[ignore]` e2e tests use it, they panic
  with an install hint when it is missing, and `gates.sh` skips them without tmux (CI has it).
- `tests/kube.rs` shim tests take the same kind of mutex as `tests/github/` (fork race).
- **The spawn-race tests are red only some of the time, and only on macOS.**
  `a_call_made_while_another_hangs_…` in `tests/kube.rs` and `tests/github/` start 150 rounds
  of four calls at once. Without the spawn lock the kubectl one failed in about half its runs
  at 60 rounds and the `gh` one in every run; on Linux both always pass. One green run of
  either is no proof the lock is still in place.
- **A shim's first run is slow, and a killed shell talks.** Measured on macOS 2026-11-11: the
  first exec of a freshly written script took 160 to 220 ms at the median on a busy machine
  (p99 285 to 603 ms, one of 2.4 s) against 7 ms for a file that had run before, and every
  shim test writes a new file. A 300 ms deadline was therefore often over before the shim's
  first line, and `tests/kube.rs` failed in 14 of 266 runs under load. A test that needs the
  deadline to cut a running shim goes through `time_out_once_ready` (`tests/support/mod.rs`):
  the shim writes
  `$0.ready` before it hangs, and the call is repeated with a doubled deadline until that file
  is there. A test whose shim exits on its own takes a long deadline instead. A shim that
  hangs ends in `exec sleep`: killing the group kills `sleep` and `sh` together, and a `sh`
  that outlived its child by a moment wrote `Killed: 9 sleep 5` to stderr, which then showed
  up in the logged line. A test that asserts the `did not answer within Ns` wording needs whole
  seconds (1 s and 2 s in `tests/github/deadline.rs`), so each such `gh` test costs a second or
  two of the serialised `tests/github/` run: keep one per kind of call (a read, a write) and
  test each write's wording through `Aftermath::wording`, which spawns nothing.
- `tests/e2e/` runs the real binary in a scratch tmux server (`-L`, `-f /dev/null`) with
  `HOME` in a tempdir and a `gh` shell shim that prints `tests/fixtures/prs.json`. The pane
  command must be `env HOME=… PATH=… <binary>`: `respawn-pane -e PATH=…` looked right but
  the pane's login shell rebuilt `PATH` (macOS `path_helper` and rc files), the shim was
  never found and the real `gh` ran. Sockets are per test so parallel tests never share a
  server.
- **A scratch `HOME` does not isolate the config or the log.** `XDG_CONFIG_HOME`,
  `CONVEYOR_CONFIG`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` and `CONVEYOR_LOG` outrank `HOME` (and `CONVEYOR_DENYLIST`
  names the real denylist, so the `ship.sh` and `scrub-check.sh` tests remove it), and a shell that exports one made the e2e panes and `screenshots.sh` read the
  real config (real repo names on screen, three e2e failures that CI never saw). Both launch the
  binary with `env -u XDG_CONFIG_HOME -u CONVEYOR_CONFIG -u XDG_STATE_HOME -u XDG_CACHE_HOME -u CONVEYOR_LOG …`; any new launcher must do the same.
- **`gh` shim tests share one process, so they race on fork.** `tests/github/` writes a
  shell script per test and spawns it; on Linux CI one test's `fs::write` was still open when
  another test's `Command` forked, the child inherited the fd and `exec` failed with
  `ExecutableFileBusy` ("Text file busy"). It never showed on macOS and passed on the PR run,
  then failed on `main` after the rebase merge. Every test that creates a shim now takes the
  `SHIMS` mutex for its whole body. Any new test that writes an executable and runs it in the
  same test binary must do the same (or run it in a separate process such as tmux, as e2e
  does). Treat a green PR run as no proof against this class: it is timing-dependent.
  `tests/scripts/` needs no mutex because it writes no executable: every shim is a symlink
  to a tracked script, and the scripts under test are symlinked into the scratch directory.
  The pager tests write `pager.sh` and run it: nextest, which CI and `gates.sh` run, gives each
  test a process of its own, so that race only shows under a plain `cargo test`.
- **`awk` is `mawk` here and `gawk` in a UTF-8 locale on the CI runner.** `mawk` counts bytes,
  `gawk` counts characters, so a script that measured `" → "` as 5 (its UTF-8 bytes) passed
  locally and failed `check` on #127. Measure a non-ASCII separator with `length()` and find it
  with `index()`, and before pushing a script that handles one, run its tests once with `gawk`
  first on `PATH` as `awk` and `LC_ALL=C.UTF-8`.
- **A scratch repository's `scripts/` are symlinks to the real scripts.** `link_script` links
  them, so a test that writes to one of those paths (`committed(&work, "scripts/<name>.sh", …)`)
  writes through the link and overwrites the tracked script in the worktree, and every later
  test runs the overwritten one. A test that needs a changed file under `scripts/` uses a name
  no test links.
- A card's first line in a 40-column pane holds about 30 characters after the bar, glyph and
  the right-aligned figure; a build card's title gets a line of its own and about `width - 4`.
  Card tests read line groups, not one line per row: a build card is four lines, so row `n`
  starts at screen line `1 + 4n` and a test that wants a third card needs a terminal taller
  than the 12-row default. The helper that finds the selected card looks for `│▌`.
- **`Harness::screen()` is the text a person reads, not the cells.** A linked `#N` holds an
  OSC 8 escape in each of its cells (see `src/ui/AGENTS.md`); `screen()` drops the escapes and
  keeps the character, so text assertions and snapshots never see them. Assert on links with
  `Harness::links()`, which returns `(text, url)` per link, column by column; `h.cell(x, y)`
  still returns the raw cell, escape included.
- **Snapshots carry `vX.Y.Z`, not the crate version.** Every snapshot in `tests/snapshots.rs`
  goes through `versionless(h.screen())`, which swaps the footer logo for a placeholder and
  pads the line back to the terminal width, so a release bump touches no `.snap` file.
  `no_snapshot_carries_the_crate_version` fails for a new snapshot taken from a bare
  `h.screen()`. The real version on screen is asserted in `tests/prs/footer.rs`.
- **The `gh` shim in e2e dispatches on the query text.** Match the queue query
  on `repository(owner`, not `mergeQueue`: the PR query also contains `mergeQueueEntry`.
  The batched pull request lookup is written `repository(name:` so it misses that route and
  falls to the default one, which answers no commit: the shim keeps serving pull requests
  through the REST routes.
- **Tests build model structs through `tests/support/`, never with a full literal.** A struct
  from `src/model/`, `src/config.rs` or `src/app/` comes from a `support` builder (then mutated
  field by field) or from a literal ending in `..Default::default()`, so a new field costs one
  edit in `tests/support/mod.rs` instead of one per test binary.
- **`tests/scripts/` runs the scripts themselves** in a scratch directory and a scratch git
  repository, with `cargo`, `gh` and the scripts they call replaced by symlinks to
  `tests/fixtures/record-call.sh`, which appends its name and argv to `$CALLS_LOG` and exits 1
  for a call whose argv starts with `$FAILING_CALL` (how a ship test says the branch has no
  pull request yet). Where a script reads what `gh` prints (`release-tag.sh`,
  `release-unfinished.sh`, `formula-version.sh`, `previous-tag.sh`), `gh` is a symlink to
  `tests/fixtures/reply-call.sh` instead: it records the same line, exits 1 with
  `$FAILING_STDERR` on stderr for a call whose argv starts with `$FAILING_CALL`, else prints
  every file in `$REPLIES` whose name is part of its argv.
- **When `gates.sh` skips the script tests** it runs `cargo nextest run --lib --bins` with a
  `--test` for every other target it finds as `tests/*.rs` or `tests/*/main.rs` (but `e2e` when
  tmux is installed, which runs in a step of its own), then `cargo test --doc`.
- **A reader in a pipeline reads to the end.** Under `set -o pipefail`, a writer still writing
  when its reader leaves dies of `SIGPIPE` (status 141) and fails the script; below a pipe
  buffer it is timing, so a green run proves nothing. In a script or a workflow, never pipe into
  `head`, `grep -q`, `grep -m`, `sed q`, `read`, a loop that `break`s, or an `awk` that calls
  `exit` outside `BEGIN` and `END`: remember the first answer (`!found && ... { print; found = 1 }`),
  `next` past the rest, set the status in `END`, take the first line with `sed -n 1p`, or feed
  the reader a here-string or a file. `tests/scripts/pipe_readers.rs` reads `scripts/*.sh` as
  shell and fails, naming the file and line, on a pipe into `head`, `read` or a `grep` with `-q`,
  `-m`, `-l`, `-L` or their long names, and on an `exit` outside `BEGIN` and `END` in an awk
  program written as one single-quoted word. It cannot see an awk program held in a variable,
  read from a file, double-quoted or given in a here-document; a reader started through another
  program (`xargs`, `env`, `sh -c`, `eval`); `sed q`, `perl`, `python` or a loop that `break`s:
  this rule covers those.
- **A blocked `gates.sh` outlives a test that panics.** A test that starts a `gates.sh` that can
  wait or block runs it as a `Gates` of `tests/scripts/gates_lock.rs`: its own process group,
  killed on drop, the test failing while any of it survives. The lock tests hold a gate open
  with `tests/fixtures/held-gate.sh` (`GATE_HELD`, released by `<GATE_HELD>.release`, exiting
  with `GATE_STATUS`) and a `--full` ship's dev install with `tests/fixtures/held-install.sh`
  (`INSTALL_HELD`), so they wait on files the test controls, never on time; an `ln` that fails
  is `tests/fixtures/failing-ln.sh` (`LN_FAILS`, `LN_FAILS_ONCE`, `REAL_LN`) and a `sleep` that
  logs its arguments to `SLEEPS_LOG` is `tests/fixtures/recording-sleep.sh` (`REAL_SLEEP`). A
  test that bounds the lock wait gives it at least 2 s: bash's `SECONDS` can tick to 1 right
  after it is set.
- **A terminal is `script(1)`.** The tests that prove a ship or a scrub never opens a pager run
  it through `on_a_terminal` (`tests/scripts/helpers.rs`), which wraps it in `script`
  (`script -q /dev/null` on macOS, `script -qec` on Linux), since git pages only on a terminal.
