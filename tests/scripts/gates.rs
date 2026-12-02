use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::helpers::{calls, git, link_script, recorder, repository, sandbox_bin, stderr, which};

#[test]
fn gates_with_tmux_run_the_e2e_tests_after_the_rest_on_two_threads() {
    let dir = tempfile::tempdir().unwrap();
    let bin = gates_sandbox(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = gates(dir.path());

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 6);
    assert_eq!(calls(dir.path())[0], "scrub-check.sh ");
    assert_eq!(calls(dir.path())[1], "cargo fmt --check");
    assert_eq!(
        calls(dir.path())[2],
        "cargo clippy --all-targets -- -D warnings"
    );
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml"
    );
    assert_eq!(calls(dir.path())[4], "cargo test --doc");
    assert_eq!(
        calls(dir.path())[5],
        "cargo nextest run --config-file .github/nextest.toml --test e2e --run-ignored all"
    );
}

#[test]
fn gates_without_tmux_run_the_plain_tests() {
    let dir = tempfile::tempdir().unwrap();
    gates_sandbox(dir.path());

    let output = gates(dir.path());

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 5);
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml"
    );
}

#[test]
fn gates_without_tmux_say_they_skipped_the_e2e_tests() {
    let dir = tempfile::tempdir().unwrap();
    gates_sandbox(dir.path());

    let output = gates(dir.path());

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(
            "==> skipping the ignored e2e tests: tmux is not installed (brew install tmux); CI runs them\n"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn gates_with_tmux_say_nothing_about_skipping_the_e2e_tests() {
    let dir = tempfile::tempdir().unwrap();
    let bin = gates_sandbox(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = gates(dir.path());

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        !stderr(&output).contains("skipping the ignored e2e tests"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn gates_on_a_branch_the_script_tests_do_not_read_run_every_other_test_target() {
    let dir = tempfile::tempdir().unwrap();
    let bin = gates_repository(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 6);
    assert_eq!(calls(dir.path())[0], "scrub-check.sh ");
    assert_eq!(calls(dir.path())[1], "cargo fmt --check");
    assert_eq!(
        calls(dir.path())[2],
        "cargo clippy --all-targets -- -D warnings"
    );
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml --lib --bins --test cli --test plans --test prs"
    );
    assert_eq!(calls(dir.path())[4], "cargo test --doc");
    assert_eq!(
        calls(dir.path())[5],
        "cargo nextest run --config-file .github/nextest.toml --test e2e --run-ignored all"
    );
}

#[test]
fn gates_without_tmux_that_skip_the_script_tests_run_the_plain_other_targets() {
    let dir = tempfile::tempdir().unwrap();
    gates_repository(dir.path());

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 5);
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml --lib --bins --test cli --test plans --test e2e --test prs"
    );
    assert_eq!(calls(dir.path())[4], "cargo test --doc");
}

#[test]
fn gates_that_skip_the_script_tests_say_why_and_that_ci_runs_them() {
    let dir = tempfile::tempdir().unwrap();
    gates_repository(dir.path());

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(
            "==> skipping the script tests: nothing on this branch reaches the script tests; CI runs them\n"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn gates_on_a_branch_that_touches_a_script_run_every_test_target() {
    let dir = tempfile::tempdir().unwrap();
    let bin = gates_repository(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();
    fs::write(dir.path().join("work/scripts/another.sh"), "").unwrap();

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 6);
    assert_eq!(calls(dir.path())[0], "scrub-check.sh ");
    assert_eq!(calls(dir.path())[1], "cargo fmt --check");
    assert_eq!(
        calls(dir.path())[2],
        "cargo clippy --all-targets -- -D warnings"
    );
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml"
    );
    assert_eq!(calls(dir.path())[4], "cargo test --doc");
    assert_eq!(
        calls(dir.path())[5],
        "cargo nextest run --config-file .github/nextest.toml --test e2e --run-ignored all"
    );
    assert!(
        !stderr(&output).contains("skipping the script tests"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn gates_in_ci_never_skip_the_script_tests() {
    let dir = tempfile::tempdir().unwrap();
    let bin = gates_repository(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = repository_gates(dir.path(), Some("true"));

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 6);
    assert_eq!(calls(dir.path())[0], "scrub-check.sh ");
    assert_eq!(calls(dir.path())[1], "cargo fmt --check");
    assert_eq!(
        calls(dir.path())[2],
        "cargo clippy --all-targets -- -D warnings"
    );
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml"
    );
    assert_eq!(calls(dir.path())[4], "cargo test --doc");
    assert_eq!(
        calls(dir.path())[5],
        "cargo nextest run --config-file .github/nextest.toml --test e2e --run-ignored all"
    );
}

#[test]
fn gates_on_a_docs_only_branch_run_the_scrub_the_format_and_the_markdown_tests_only() {
    let dir = tempfile::tempdir().unwrap();
    let bin = docs_only_gates_repository(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 3);
    assert_eq!(calls(dir.path())[0], "scrub-check.sh ");
    assert_eq!(calls(dir.path())[1], "cargo fmt --check");
    assert_eq!(
        calls(dir.path())[2],
        "cargo nextest run --config-file .github/nextest.toml --test readme --test plans --test agents_size --test layout"
    );
}

#[test]
fn gates_that_skip_the_tests_say_why_and_that_ci_runs_them() {
    let dir = tempfile::tempdir().unwrap();
    docs_only_gates_repository(dir.path());

    let output = repository_gates(dir.path(), None);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        "==> skipping the tests: only Markdown outside the binary changed on this branch; CI runs them\n"
    );
}

#[test]
fn gates_in_ci_never_skip_the_tests_of_a_docs_only_branch() {
    let dir = tempfile::tempdir().unwrap();
    let bin = docs_only_gates_repository(dir.path());
    symlink(which("true"), bin.join("tmux")).unwrap();

    let output = repository_gates(dir.path(), Some("true"));

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 6);
    assert_eq!(
        calls(dir.path())[3],
        "cargo nextest run --config-file .github/nextest.toml"
    );
}

fn gates_sandbox(root: &Path) -> PathBuf {
    let bin = sandbox_bin(root);
    link_script(root, "gates.sh");
    link_script(root, "gates-lock.sh");
    link_script(root, "script-tests-skippable.sh");
    link_script(root, "docs-only.sh");
    symlink(recorder(), root.join("scripts/scrub-check.sh")).unwrap();
    bin
}

fn gates(root: &Path) -> Output {
    Command::new(root.join("scripts/gates.sh"))
        .env_clear()
        .env("PATH", root.join("bin"))
        .env("CALLS_LOG", root.join("calls.log"))
        .env("GIT_CEILING_DIRECTORIES", root)
        .output()
        .unwrap()
}

fn gates_repository(root: &Path) -> PathBuf {
    let bin = sandbox_bin(root);
    let work = repository(root);
    link_script(&work, "gates.sh");
    link_script(&work, "gates-lock.sh");
    link_script(&work, "script-tests-skippable.sh");
    link_script(&work, "docs-only.sh");
    symlink(recorder(), work.join("scripts/scrub-check.sh")).unwrap();
    for target in [
        "tests/cli.rs",
        "tests/e2e/main.rs",
        "tests/plans.rs",
        "tests/prs/main.rs",
        "tests/scripts/main.rs",
        "tests/support/mod.rs",
        "tests/fixtures/prs.json",
    ] {
        let file = work.join(target);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-qm", "the gates"]);
    git(&work, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    fs::write(work.join("src/main.rs"), "fn main() { }\n").unwrap();
    bin
}

fn docs_only_gates_repository(root: &Path) -> PathBuf {
    let bin = gates_repository(root);
    let work = root.join("work");
    git(&work, &["checkout", "--", "src/main.rs"]);
    fs::write(work.join("AGENTS.md"), "reworded\n").unwrap();
    bin
}

fn repository_gates(root: &Path, ci: Option<&str>) -> Output {
    let mut command = Command::new(root.join("work/scripts/gates.sh"));
    command
        .env_clear()
        .env("PATH", root.join("bin"))
        .env("CALLS_LOG", root.join("calls.log"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CEILING_DIRECTORIES", root);
    if let Some(value) = ci {
        command.env("CI", value);
    }
    command.output().unwrap()
}
