use conveyor::model::prs::PrState;
use conveyor::sources::github::{CliGh, Github};

use crate::shims::{serialized, shim};

#[test]
fn pr_state_argv_reads_only_the_state() {
    let _serialized = serialized();
    assert_eq!(
        CliGh::pr_state_args("acme/webapp", 42),
        vec![
            "pr",
            "view",
            "42",
            "-R",
            "acme/webapp",
            "--json",
            "state",
            "--jq",
            ".state"
        ]
    );
}

#[test]
fn a_merged_pull_request_reads_merged() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let gh = shim(&dir, "echo MERGED");

    assert_eq!(gh.pr_state("acme/webapp", 42).unwrap(), PrState::Merged);
}

#[test]
fn a_closed_pull_request_reads_closed() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let gh = shim(&dir, "echo CLOSED");

    assert_eq!(gh.pr_state("acme/webapp", 42).unwrap(), PrState::Closed);
}

#[test]
fn an_open_pull_request_reads_open() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let gh = shim(&dir, "echo OPEN");

    assert_eq!(gh.pr_state("acme/webapp", 42).unwrap(), PrState::Open);
}

#[test]
fn a_state_it_does_not_know_is_a_failed_read() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let gh = shim(&dir, "echo");

    assert!(gh.pr_state("acme/webapp", 42).is_err());
}
