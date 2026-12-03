use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::log::Log;
use crate::sources::failure::{Failure, FailureKind};
use crate::sources::runner::{self, Ran};

pub const DEADLINE: Duration = Duration::from_secs(30);
const MISSING: &str = "argocd not found on PATH; install the argocd CLI";
const UNREACHABLE: &str = "can't reach ArgoCD: connect to the VPN and retry";
const UNREACHABLE_SAID: [&str; 6] = [
    "dial tcp",
    "no such host",
    "i/o timeout",
    "context deadline exceeded",
    "code = unavailable",
    "connection refused",
];
const LOGGED_OUT_SAID: [&str; 4] = [
    "code = unauthenticated",
    "token is expired",
    "argocd login",
    "server address unspecified",
];
const REFUSED_SAID: [&str; 1] = ["code = permissiondenied"];

pub trait Argocd {
    fn sync(&self, app: &str) -> Result<(), Failure>;
}

pub struct CliArgocd {
    program: PathBuf,
    log: Log,
    deadline: Duration,
}

impl Default for CliArgocd {
    fn default() -> Self {
        Self::with_program("argocd".into())
    }
}

impl CliArgocd {
    pub fn with_program(program: PathBuf) -> Self {
        Self {
            program,
            log: Log::default(),
            deadline: DEADLINE,
        }
    }

    pub fn with_log(self, log: Log) -> Self {
        Self { log, ..self }
    }

    pub fn with_deadline(self, deadline: Duration) -> Self {
        Self { deadline, ..self }
    }
}

impl Argocd for CliArgocd {
    fn sync(&self, app: &str) -> Result<(), Failure> {
        let args: Vec<String> = ["app", "sync", app, "--async"]
            .iter()
            .map(|arg| arg.to_string())
            .collect();
        let started = Instant::now();
        let ran = runner::run(
            Command::new(&self.program).args(&args).stdin(Stdio::null()),
            Some(self.deadline),
        );
        let output = match ran {
            Ok(Ran::Finished(output)) => Ok(output),
            Ok(Ran::TimedOut(stderr)) => {
                self.log
                    .timed_out("argocd", &args, started.elapsed(), &stderr);
                return Err(Failure::unanswered_by(
                    "argocd",
                    "may be syncing",
                    self.deadline.as_secs(),
                    format!("{UNREACHABLE}; the sync may have started"),
                ));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                Err(io::Error::new(io::ErrorKind::NotFound, MISSING))
            }
            Err(err) => Err(err),
        };
        self.log.call("argocd", &args, started.elapsed(), &output);
        let output = output?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let exited = match output.status.code() {
            Some(code) => format!("argocd exited with {code}"),
            None => "argocd stopped by a signal".to_string(),
        };
        Err(said(app, stderr.trim(), exited))
    }
}

fn said(app: &str, stderr: &str, exited: String) -> Failure {
    let lower = stderr.to_lowercase();
    let holds = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if holds(&UNREACHABLE_SAID) {
        return Failure::of(FailureKind::Offline, UNREACHABLE.to_string());
    }
    if holds(&LOGGED_OUT_SAID) {
        return Failure::of(
            FailureKind::NotSignedIn,
            "not logged in to ArgoCD: run argocd login <server>".to_string(),
        );
    }
    if holds(&REFUSED_SAID) {
        return Failure::from(format!(
            "ArgoCD refused the sync of {app}: check the app name or ask for sync access"
        ));
    }
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let fatal = lines
        .iter()
        .find(|line| line.starts_with("FATA[") || line.contains("level=fatal"));
    let last = lines
        .iter()
        .rev()
        .find(|line| !line.starts_with("WARN[") && !line.contains("level=warning"));
    Failure::from(fatal.or(last).map_or(exited, |line| line.to_string()))
}
