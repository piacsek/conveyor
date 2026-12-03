mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use conveyor::log::Log;
use conveyor::sources::argocd::{Argocd, CliArgocd};
use conveyor::sources::failure::{Failure, FailureKind, Unanswered};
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
fn code_unavailable_reads_as_unreachable() {
    let err = said("FATA[0030] rpc error: code = Unavailable desc = timeout while connecting");

    assert_eq!(err.to_string(), UNREACHABLE);
    assert_eq!(err.kind(), FailureKind::Offline);
    assert_eq!(err.unanswered_write(), None);
}

#[test]
fn a_refused_connection_reads_as_unreachable() {
    let err = said("FATA[0000] Post \"https://argocd.acme.test/session\": connection refused");

    assert_eq!(err.to_string(), UNREACHABLE);
}

#[test]
fn an_app_named_timeout_that_is_not_found_reads_as_argocds_own_line() {
    let err = said_for(
        "timeout-svc",
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"timeout-svc\" not found",
    );

    assert_eq!(
        err.to_string(),
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"timeout-svc\" not found"
    );
}

#[test]
fn an_unreadable_local_config_is_not_a_refused_sync() {
    let err = said("FATA[0000] open /home/me/.config/argocd/config: permission denied");

    assert_eq!(
        err.to_string(),
        "FATA[0000] open /home/me/.config/argocd/config: permission denied"
    );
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

    assert_eq!(
        err.to_string(),
        "can't reach ArgoCD: connect to the VPN and retry; the sync may have started"
    );
    assert_eq!(err.kind(), FailureKind::TimedOut);
    let unanswered: Unanswered = err.unanswered_write().unwrap();
    assert_eq!(unanswered.aftermath, "may be syncing");
    assert_eq!(unanswered.program, "argocd");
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
fn a_refused_sync_says_to_check_the_name_or_ask_for_access() {
    let err = said(
        "FATA[0000] rpc error: code = PermissionDenied desc = permission denied: applications, sync, default/acme-uat",
    );

    assert_eq!(
        err.to_string(),
        "ArgoCD refused the sync of acme-uat: check the app name or ask for sync access"
    );
    assert_eq!(err.kind(), FailureKind::Other);
}

#[test]
fn an_app_named_unauthenticated_that_is_not_found_reads_as_argocds_own_line() {
    let err = said_for(
        "unauthenticated-proxy",
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"unauthenticated-proxy\" not found",
    );

    assert_eq!(
        err.to_string(),
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"unauthenticated-proxy\" not found"
    );
}

#[test]
fn a_grpc_web_warning_before_the_fatal_line_is_skipped() {
    let err = said(
        "WARN[0000] Failed to invoke grpc call. Use flag --grpc-web in grpc calls. To avoid this warning message, use flag --grpc-web.\nFATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"acme-uat\" not found",
    );

    assert_eq!(
        err.to_string(),
        "FATA[0000] rpc error: code = NotFound desc = applications.argoproj.io \"acme-uat\" not found"
    );
}

#[test]
fn a_logfmt_fatal_line_is_preferred_to_its_warning() {
    let err = said(
        "time=\"2026-12-03T00:00:00Z\" level=warning msg=\"Failed to invoke grpc call\"\ntime=\"2026-12-03T00:00:00Z\" level=fatal msg=\"application not found\"",
    );

    assert_eq!(
        err.to_string(),
        "time=\"2026-12-03T00:00:00Z\" level=fatal msg=\"application not found\""
    );
}

#[test]
fn without_a_fatal_line_the_last_line_that_is_no_warning_is_read() {
    let err = said("WARN[0000] grpc-web\nsomething broke\nit ended here\n\n");

    assert_eq!(err.to_string(), "it ended here");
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

    assert_eq!(err.to_string(), "argocd exited with 3");
}

#[test]
fn an_argocd_killed_by_a_signal_says_so() {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let argocd = shim(&dir, "kill -9 $$");

    let err = argocd.sync("acme-uat").unwrap_err();

    assert_eq!(err.to_string(), "argocd stopped by a signal");
}

fn said(stderr: &str) -> Failure {
    said_for("acme-uat", stderr)
}

fn said_for(app: &str, stderr: &str) -> Failure {
    let _serialized = serialized();
    let dir = tempfile::tempdir().unwrap();
    let message = dir.path().join("stderr");
    fs::write(&message, stderr).unwrap();
    let argocd = shim(&dir, &format!("cat '{}' >&2; exit 20", message.display()));
    argocd.sync(app).unwrap_err()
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
