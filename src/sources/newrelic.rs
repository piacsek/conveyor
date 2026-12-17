use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::log::Log;
use crate::model::memory::{PodMemory, Resource, nrql, parse};
use crate::model::usage::{self, PodUsage, ReplicaSetUsage};
use crate::sources::failure::Failure;
use crate::sources::runner::{self, Ran};

pub const DEADLINE: Duration = Duration::from_secs(30);
const MISSING: &str = "newrelic not found on PATH";
const NERDGRAPH: &str =
    "query($id: Int!, $q: Nrql!) { actor { account(id: $id) { nrql(query: $q) { results } } } }";

pub trait Newrelic {
    fn nrql(&self, account_id: u64, query: &str) -> Result<String, Failure>;
}

pub fn read_usage(
    newrelic: &impl Newrelic,
    resource: Resource,
    account_id: u64,
    cluster: &str,
    namespace: &str,
    deployment: &str,
) -> Result<Vec<PodMemory>, Failure> {
    let answer = newrelic.nrql(account_id, &nrql(resource, cluster, namespace, deployment))?;
    parse(resource, &answer).map_err(Failure::from)
}

pub fn read_pod_usage(
    newrelic: &impl Newrelic,
    account_id: u64,
    cluster: &str,
    namespace: &str,
    deployment: &str,
) -> Result<Vec<PodUsage>, Failure> {
    let answer = newrelic.nrql(account_id, &usage::nrql(cluster, namespace, deployment))?;
    usage::parse(&answer).map_err(Failure::from)
}

pub fn read_replicasets(
    newrelic: &impl Newrelic,
    account_id: u64,
    cluster: &str,
    namespace: &str,
    deployment: &str,
) -> Result<Vec<ReplicaSetUsage>, Failure> {
    let answer = newrelic.nrql(
        account_id,
        &usage::replicaset_nrql(cluster, namespace, deployment),
    )?;
    usage::parse_replicasets(&answer).map_err(Failure::from)
}

pub struct CliNewrelic {
    program: PathBuf,
    log: Log,
    deadline: Duration,
}

impl Default for CliNewrelic {
    fn default() -> Self {
        Self::with_program("newrelic".into())
    }
}

impl CliNewrelic {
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

impl Newrelic for CliNewrelic {
    fn nrql(&self, account_id: u64, query: &str) -> Result<String, Failure> {
        let variables = serde_json::json!({"id": account_id, "q": query});
        let args: Vec<String> = vec![
            "nerdgraph".to_string(),
            "query".to_string(),
            NERDGRAPH.to_string(),
            "--variables".to_string(),
            variables.to_string(),
        ];
        let started = Instant::now();
        let ran = runner::run(
            Command::new(&self.program).args(&args).stdin(Stdio::null()),
            Some(self.deadline),
        );
        let output = match ran {
            Ok(Ran::Finished(output)) => Ok(output),
            Ok(Ran::TimedOut(stderr)) => {
                self.log
                    .timed_out("newrelic", &args, started.elapsed(), &stderr);
                return Err(Failure::timed_out(format!(
                    "newrelic did not answer within {}s",
                    self.deadline.as_secs()
                )));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                Err(io::Error::new(io::ErrorKind::NotFound, MISSING))
            }
            Err(err) => Err(err),
        };
        self.log.call("newrelic", &args, started.elapsed(), &output);
        let output = output?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        let exited = match output.status.code() {
            Some(code) => format!("newrelic exited with {code}"),
            None => "newrelic stopped by a signal".to_string(),
        };
        Err(Failure::from(said(
            &String::from_utf8_lossy(&output.stderr),
            exited,
        )))
    }
}

fn said(stderr: &str, exited: String) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let fatal = lines
        .iter()
        .find(|line| line.starts_with("FATA[") || line.contains("level=fatal"));
    match fatal.or(lines.last()) {
        Some(line) if line.starts_with("FATA[") => line
            .split_once("] ")
            .map_or(line.to_string(), |(_, said)| said.trim().to_string()),
        Some(line) => message(line).unwrap_or_else(|| line.to_string()),
        None => exited,
    }
}

fn message(line: &str) -> Option<String> {
    let (_, rest) = line.split_once(" msg=")?;
    let Some(quoted) = rest.strip_prefix('"') else {
        return rest.split_whitespace().next().map(str::to_string);
    };
    let mut said = String::new();
    let mut chars = quoted.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(said),
            '\\' => said.push(chars.next()?),
            _ => said.push(c),
        }
    }
    None
}
