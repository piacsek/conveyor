mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use conveyor::log::Log;
use conveyor::sources::argocd::{Argocd, CliArgocd};
use conveyor::sources::failure::{Failure, FailureKind};
use support::time_out_once_ready;

static SHIMS: Mutex<()> = Mutex::new(());

const UNREACHABLE: &str = "can't reach ArgoCD: connect to the VPN and retry";
const LOGGED_OUT: &str = "not logged in to ArgoCD: run argocd login <server>";

#[test]
fn a_sync_runs_argocd_app_sync_async_and_logs_its_argv() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("conveyor.log");
    let args = dir.path().join("args");
    let argocd =
        shim(&dir, &format!("echo \"$*\" > '{}'", args.display())).with_log(Log::open(&file));

    let result = argocd.sync("acme-uat");

    assert_eq!(result, Ok(()));
    assert_eq!(
        fs::read_to_string(&args).unwrap(),
        "app sync acme-uat --async\n"
    );
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(" argocd app sync acme-uat --async "),
        "{text}"
    );
    assert!(text.ends_with("ms ok\n"), "{text}");
}

#[test]
fn argocd_never_reads_the_terminal() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let argocd = shim(
        &dir,
        "read line && echo \"read $line\" >&2 && exit 1; exit 0",
    );

    let result = argocd.sync("acme-uat");

    assert_eq!(result, Ok(()));
}

#[test]
fn an_argocd_missing_from_path_says_to_install_it() {
    let argocd = CliArgocd::with_program("/nonexistent/argocd".into());

    let err = argocd.sync("acme-uat").unwrap_err();

    assert_eq!(
        err.to_string(),
        "argocd not found on PATH; install the argocd CLI"
    );
    assert_eq!(err.kind(), FailureKind::ProgramMissing);
}

#[test]
fn a_timeout_in_stderr_reads_as_unreachable() {
    let err = said("FATA[0030] rpc error: code = Unavailable desc = timeout while connecting");

    assert_eq!(err.to_string(), UNREACHABLE);
    assert_eq!(err.kind(), FailureKind::Offline);
}

#[test]
fn a_dial_tcp_error_reads_as_unreachable() {
    let err = said("FATA[0000] dial tcp 10.0.0.1:443: connect: connection refused");

    assert_eq!(err.to_string(), UNREACHABLE);
}

#[test]
fn no_such_host_reads_as_unreachable() {
    let err = said("FATA[0000] lookup argocd.acme.test: no such host");

    assert_eq!(err.to_string(), UNREACHABLE);
}

#[test]
fn an_io_timeout_reads_as_unreachable() {
    let err = said("FATA[0020] read tcp 10.0.0.2:5555->10.0.0.1:443: i/o timeout");

    assert_eq!(err.to_string(), UNREACHABLE);
}

#[test]
fn a_context_deadline_exceeded_reads_as_unreachable() {
    let err = said("FATA[0030] rpc error: code = Unavailable desc = context deadline exceeded");

    assert_eq!(err.to_string(), UNREACHABLE);
}

#[test]
fn an_argocd_that_never_answers_reads_as_unreachable() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("conveyor.log");
    let ready = dir.path().join("bin").join("argocd.ready");
    let argocd = shim(&dir, "touch \"$0.ready\"\nexec sleep 5").with_log(Log::open(&file));

    let err = time_out_once_ready(&ready, argocd, CliArgocd::with_deadline, |argocd| {
        argocd.sync("acme-uat")
    })
    .unwrap_err();

    assert_eq!(err.to_string(), UNREACHABLE);
    assert_eq!(err.kind(), FailureKind::TimedOut);
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("ms timed out"), "{text}");
}

#[test]
fn an_expired_token_says_to_log_in() {
    let err = said(
        "FATA[0000] rpc error: code = Unauthenticated desc = invalid session: token has invalid claims: token is expired",
    );

    assert_eq!(err.to_string(), LOGGED_OUT);
    assert_eq!(err.kind(), FailureKind::NotSignedIn);
}

#[test]
fn no_server_configured_says_to_log_in() {
    let err = said("FATA[0000] Argo CD server address unspecified");

    assert_eq!(err.to_string(), LOGGED_OUT);
}

#[test]
fn a_refused_sync_says_to_ask_for_access() {
    let err = said(
        "FATA[0000] rpc error: code = PermissionDenied desc = permission denied: applications, sync, default/acme-uat",
    );

    assert_eq!(
        err.to_string(),
        "ArgoCD refused the sync of acme-uat: ask for sync access"
    );
    assert_eq!(err.kind(), FailureKind::Other);
}

#[test]
fn any_other_failure_reads_as_the_first_line_of_stderr() {
    let err = said(
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"acme-uat\" not found\nsecond line",
    );

    assert_eq!(
        err.to_string(),
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"acme-uat\" not found"
    );
}

#[test]
fn a_failure_with_nothing_on_stderr_names_the_exit() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let argocd = shim(&dir, "exit 3");

    let err = argocd.sync("acme-uat").unwrap_err();

    assert_eq!(err.to_string(), "argocd exited with exit status: 3");
}

fn said(stderr: &str) -> Failure {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let message = dir.path().join("stderr");
    fs::write(&message, stderr).unwrap();
    let argocd = shim(&dir, &format!("cat '{}' >&2; exit 20", message.display()));
    argocd.sync("acme-uat").unwrap_err()
}

fn serialized() -> MutexGuard<'static, ()> {
    SHIMS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn shim(dir: &tempfile::TempDir, script: &str) -> CliArgocd {
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let argocd = bin.join("argocd");
    fs::write(&argocd, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&argocd, fs::Permissions::from_mode(0o755)).unwrap();
    CliArgocd::with_program(argocd).with_deadline(Duration::from_secs(30))
}
