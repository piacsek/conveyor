use std::fs;
use std::path::Path;
use std::process::Output;

use super::{denylist, local_subject, pushed, pushed_subject, ship_sandbox, shipping};
use crate::helpers::{another_build, calls, link_conveyor_dev, link_script, stderr, stdout};

#[test]
fn a_full_ship_runs_the_gates_and_skips_the_dev_install_saying_why() {
    let dir = tempfile::tempdir().unwrap();
    let work = ship_sandbox(dir.path());
    link_conveyor_dev(dir.path(), &another_build(dir.path()));
    fs::write(work.join("README.md"), "changed\n").unwrap();

    let output = full_ship(dir.path(), "docs: readme");

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 3);
    assert_eq!(calls(dir.path())[0], "cargo fmt");
    assert_eq!(calls(dir.path())[1], "gates.sh ");
    assert_eq!(calls(dir.path())[2], "gh pr view topic --json number");
    assert!(
        stdout(&output).contains(
            "skipping dev-install: nothing on this branch feeds the binary, and conveyor-dev is another worktree's build\n"
        ),
        "{}",
        stdout(&output)
    );
    assert_eq!(pushed_subject(dir.path()), "docs: readme");
}

#[test]
fn a_full_ship_runs_the_dev_install_when_the_commit_feeds_the_binary() {
    let dir = tempfile::tempdir().unwrap();
    let work = ship_sandbox(dir.path());
    link_conveyor_dev(dir.path(), &another_build(dir.path()));
    fs::write(work.join("src/main.rs"), "fn main() { }\n").unwrap();

    let output = full_ship(dir.path(), "fix: main");

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 4);
    assert_eq!(calls(dir.path())[0], "cargo fmt");
    assert_eq!(calls(dir.path())[1], "gates.sh ");
    assert_eq!(calls(dir.path())[2], "dev-install.sh ");
    assert_eq!(calls(dir.path())[3], "gh pr view topic --json number");
    assert!(
        !stdout(&output).contains("skipping dev-install"),
        "{}",
        stdout(&output)
    );
    assert_eq!(pushed_subject(dir.path()), "fix: main");
}

#[test]
fn a_full_first_ship_opens_the_draft_under_the_message_not_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let work = ship_sandbox(dir.path());
    link_conveyor_dev(dir.path(), &another_build(dir.path()));
    fs::write(work.join("README.md"), "changed\n").unwrap();

    let output = shipping(dir.path(), &["--full", "docs: readme"])
        .env("FAILING_CALL", "pr view")
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(calls(dir.path()).len(), 4);
    assert_eq!(calls(dir.path())[1], "gates.sh ");
    assert_eq!(
        calls(dir.path())[3],
        "gh pr create --draft --assignee @me --title docs: readme --body "
    );
    assert_eq!(pushed_subject(dir.path()), "docs: readme");
}

#[test]
fn a_full_ship_whose_gates_find_a_listed_term_commits_and_pushes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let work = ship_sandbox(dir.path());
    scrubbing_gates(&work);
    link_conveyor_dev(dir.path(), &another_build(dir.path()));
    denylist(dir.path(), "zz-secret-term\n");
    fs::write(work.join("notes.md"), "notes about zz-secret-term\n").unwrap();

    let output = full_ship(dir.path(), "docs: notes");

    assert!(!output.status.success(), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("scrub-check: denylisted terms found"),
        "{}",
        stderr(&output)
    );
    assert!(!pushed(dir.path()));
}

#[test]
fn a_full_ship_commits_and_pushes_nothing_when_what_it_staged_holds_a_listed_term_the_gates_never_saw()
 {
    let dir = tempfile::tempdir().unwrap();
    let work = ship_sandbox(dir.path());
    link_conveyor_dev(dir.path(), &another_build(dir.path()));
    denylist(dir.path(), "zz-secret-term\n");
    fs::write(work.join("notes.md"), "notes about zz-secret-term\n").unwrap();

    let output = full_ship(dir.path(), "docs: notes");

    assert!(!output.status.success(), "{}", stdout(&output));
    assert_eq!(calls(dir.path()).len(), 3);
    assert_eq!(calls(dir.path())[0], "cargo fmt");
    assert_eq!(calls(dir.path())[1], "gates.sh ");
    assert_eq!(calls(dir.path())[2], "dev-install.sh ");
    assert_eq!(local_subject(&work), "initial");
    assert!(!pushed(dir.path()));
}

fn full_ship(root: &Path, message: &str) -> Output {
    shipping(root, &["--full", message]).output().unwrap()
}

fn scrubbing_gates(work: &Path) {
    fs::remove_file(work.join("scripts/gates.sh")).unwrap();
    link_script(work, "gates.sh");
}
