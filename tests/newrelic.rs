mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use conveyor::log::Log;
use conveyor::model::memory::Resource;
use conveyor::sources::failure::{Failure, FailureKind};
use conveyor::sources::newrelic::{CliNewrelic, Newrelic, read_usage};
use support::time_out_once_ready;

static SHIMS: Mutex<()> = Mutex::new(());

#[test]
fn a_read_runs_one_nerdgraph_query_with_the_account_and_nrql_as_variables_and_logs_it() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("conveyor.log");
    let args = dir.path().join("args");
    let newrelic = shim(
        &dir,
        &format!(
            "printf '%s\\n' \"$@\" > '{}'; echo '{{\"actor\": {{\"account\": {{\"nrql\": {{\"results\": []}}}}}}}}'",
            args.display()
        ),
    )
    .with_log(Log::open(&file));

    let pods = read_usage(
        &newrelic,
        Resource::Memory,
        1234567,
        "acme's-prod",
        "web",
        "api",
    );

    assert_eq!(pods, Ok(Vec::new()));
    let argv = fs::read_to_string(&args).unwrap();
    let argv: Vec<&str> = argv.lines().collect();
    assert_eq!(argv.len(), 5);
    assert_eq!(argv[0], "nerdgraph");
    assert_eq!(argv[1], "query");
    assert_eq!(
        argv[2],
        "query($id: Int!, $q: Nrql!) { actor { account(id: $id) { nrql(query: $q) { results } } } }"
    );
    assert_eq!(argv[3], "--variables");
    let variables: serde_json::Value = serde_json::from_str(argv[4]).unwrap();
    assert_eq!(variables["id"], 1234567);
    assert_eq!(
        variables["q"],
        "SELECT max(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme\\'s-prod' AND namespaceName = 'web' AND containerName = 'api' FACET podName LIMIT MAX SINCE 1 hour ago TIMESERIES 1 minute"
    );
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(" newrelic nerdgraph query "), "{text}");
    assert!(text.ends_with("ms ok\n"), "{text}");
}

#[test]
fn a_nerdgraph_error_answered_with_exit_0_is_the_failure() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let newrelic = shim(
        &dir,
        "echo '{\"actor\": null, \"errors\": [{\"message\": \"Not authorized to access account\"}]}'",
    );

    let err = read_usage(&newrelic, Resource::Memory, 1, "acme-prod", "web", "api").unwrap_err();

    assert_eq!(err.to_string(), "Not authorized to access account");
}

#[test]
fn the_pods_it_answers_are_parsed() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let answer = dir.path().join("answer.json");
    fs::write(&answer, include_str!("fixtures/memory.json")).unwrap();
    let newrelic = shim(&dir, &format!("cat '{}'", answer.display()));

    let pods = read_usage(&newrelic, Resource::Memory, 1, "acme-prod", "web", "api").unwrap();

    assert_eq!(pods.len(), 2);
    assert_eq!(pods[1].pod, "api-7c9d8b6f5-x2k4q");
}

#[test]
fn newrelic_never_reads_the_terminal() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let newrelic = shim(&dir, "read line && exit 1; echo '[]'");

    let answer = newrelic.nrql(1, "SELECT 1");

    assert_eq!(answer, Ok("[]\n".to_string()));
}

#[test]
fn a_newrelic_missing_from_path_says_so() {
    let newrelic = CliNewrelic::with_program("/nonexistent/newrelic".into());

    let err = newrelic.nrql(1, "SELECT 1").unwrap_err();

    assert_eq!(err.to_string(), "newrelic not found on PATH");
    assert_eq!(err.kind(), FailureKind::ProgramMissing);
}

#[test]
fn a_fatal_line_is_shown_without_its_log_prefix() {
    let err = said(
        "WARN[0000] a newer version is available\nFATA[0000] an API key is required, set a default profile or use the NEW_RELIC_API_KEY environment variable\n",
    );

    assert_eq!(
        err.to_string(),
        "an API key is required, set a default profile or use the NEW_RELIC_API_KEY environment variable"
    );
}

#[test]
fn a_piped_fatal_line_shows_only_its_message_unquoted() {
    let err = said(
        "time=\"2026-12-16T23:40:01Z\" level=warning msg=\"a newer version is available\"\ntime=\"2026-12-16T23:40:02Z\" level=fatal msg=\"NRQL error: \\\"podName\\\" is not a facet\"\n",
    );

    assert_eq!(err.to_string(), "NRQL error: \"podName\" is not a facet");
}

#[test]
fn without_a_fatal_line_the_last_line_is_shown() {
    let err = said("first\n401 Unauthorized\n\n");

    assert_eq!(err.to_string(), "401 Unauthorized");
}

#[test]
fn a_silent_failure_names_the_exit_code() {
    let err = said("");

    assert_eq!(err.to_string(), "newrelic exited with 20");
}

#[test]
fn a_newrelic_that_hangs_is_cut_at_its_deadline() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("conveyor.log");
    let ready = dir.path().join("bin").join("newrelic.ready");
    let newrelic = shim(&dir, "touch \"$0.ready\"\nexec sleep 5").with_log(Log::open(&file));

    let err = time_out_once_ready(&ready, newrelic, CliNewrelic::with_deadline, |newrelic| {
        newrelic.nrql(1, "SELECT 1")
    })
    .unwrap_err();

    assert!(
        err.to_string()
            .starts_with("newrelic did not answer within "),
        "{err}"
    );
    assert_eq!(err.kind(), FailureKind::TimedOut);
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("ms timed out"), "{text}");
}

fn said(stderr: &str) -> Failure {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let message = dir.path().join("stderr");
    fs::write(&message, stderr).unwrap();
    let newrelic = shim(&dir, &format!("cat '{}' >&2; exit 20", message.display()));
    newrelic.nrql(1, "SELECT 1").unwrap_err()
}

fn serialized() -> MutexGuard<'static, ()> {
    SHIMS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn shim(dir: &tempfile::TempDir, script: &str) -> CliNewrelic {
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let newrelic = bin.join("newrelic");
    fs::write(&newrelic, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&newrelic, fs::Permissions::from_mode(0o755)).unwrap();
    CliNewrelic::with_program(newrelic).with_deadline(Duration::from_secs(30))
}
