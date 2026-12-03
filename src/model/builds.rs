use std::time::{Duration, SystemTime};

use crate::model::prs::parse_timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuildStatus {
    Success,
    Failure,
    Running,
    Queued,
    Cancelled,
    #[default]
    Unknown,
}

impl BuildStatus {
    pub fn is_settled(self) -> bool {
        !matches!(self, BuildStatus::Running | BuildStatus::Queued)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PullRef {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Build {
    pub id: u64,
    pub run_number: u64,
    pub attempt: u64,
    pub status: BuildStatus,
    pub sha: String,
    pub title: String,
    pub actor: String,
    pub url: String,
    pub created_at: Option<SystemTime>,
    pub started_at: Option<SystemTime>,
    pub finished_at: Option<SystemTime>,
    pub pr_number: Option<u64>,
    pub pull: Option<PullRef>,
}

impl Build {
    pub fn repo(&self) -> Option<String> {
        let (base, _) = self.url.split_once("/actions/runs/")?;
        let mut parts = base.rsplitn(3, '/');
        let name = parts.next()?;
        let owner = parts.next()?;
        Some(format!("{owner}/{name}"))
    }

    pub fn pull_request(&self, repo: Option<&str>) -> Option<(u64, String)> {
        match (&self.pull, self.pr_number, repo) {
            (Some(pull), _, _) => Some((pull.number, pull.url.clone())),
            (None, Some(number), Some(repo)) => {
                Some((number, format!("https://github.com/{repo}/pull/{number}")))
            }
            _ => None,
        }
    }

    pub fn duration(&self) -> Option<Duration> {
        match self.status {
            BuildStatus::Running | BuildStatus::Queued => None,
            _ => self.finished_at?.duration_since(self.started_at?).ok(),
        }
    }

    pub fn elapsed(&self, now: SystemTime) -> Option<Duration> {
        match self.status {
            BuildStatus::Running | BuildStatus::Queued => now.duration_since(self.started_at?).ok(),
            _ => None,
        }
    }

    pub fn is_settled(&self) -> bool {
        self.status.is_settled()
    }
}

pub fn parse_runs(value: &serde_json::Value) -> Vec<Build> {
    value
        .get("workflow_runs")
        .and_then(|v| v.as_array())
        .map(|runs| runs.iter().filter_map(parse_run).collect())
        .unwrap_or_default()
}

pub fn parse_run(run: &serde_json::Value) -> Option<Build> {
    let title = text(run, "display_title");
    Some(Build {
        id: run.get("id")?.as_u64()?,
        run_number: run.get("run_number").and_then(|v| v.as_u64()).unwrap_or(0),
        attempt: run.get("run_attempt").and_then(|v| v.as_u64()).unwrap_or(1),
        status: status(
            run.get("status").and_then(|v| v.as_str()),
            run.get("conclusion").and_then(|v| v.as_str()),
        ),
        sha: text(run, "head_sha"),
        actor: run
            .pointer("/actor/login")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        url: text(run, "html_url"),
        created_at: run
            .get("created_at")
            .and_then(|v| v.as_str())
            .and_then(parse_timestamp),
        started_at: run
            .get("run_started_at")
            .and_then(|v| v.as_str())
            .and_then(parse_timestamp),
        finished_at: run
            .get("updated_at")
            .and_then(|v| v.as_str())
            .and_then(parse_timestamp),
        pr_number: pr_number_from_title(&title),
        pull: None,
        title,
    })
}

pub fn status(status: Option<&str>, conclusion: Option<&str>) -> BuildStatus {
    match (status, conclusion) {
        (Some("completed"), Some("success" | "neutral" | "skipped")) => BuildStatus::Success,
        (
            Some("completed"),
            Some("failure" | "timed_out" | "action_required" | "startup_failure"),
        ) => BuildStatus::Failure,
        (Some("completed"), Some("cancelled")) => BuildStatus::Cancelled,
        (Some("in_progress"), _) => BuildStatus::Running,
        (Some("queued" | "waiting" | "pending" | "requested"), _) => BuildStatus::Queued,
        _ => BuildStatus::Unknown,
    }
}

pub fn pr_number_from_title(title: &str) -> Option<u64> {
    title
        .trim_end()
        .strip_suffix(')')?
        .rsplit_once("(#")?
        .1
        .parse()
        .ok()
}

pub fn parse_pull_numbers(value: &serde_json::Value) -> Option<PullRef> {
    parse_pull(value.as_array()?.first()?)
}

pub fn parse_commit_pulls(value: &serde_json::Value) -> Vec<(String, Option<PullRef>)> {
    let Some(commits) = value
        .pointer("/data/repository")
        .and_then(|v| v.as_object())
    else {
        return Vec::new();
    };
    commits
        .values()
        .filter_map(|commit| {
            let sha = commit.get("oid")?.as_str()?;
            let pulls = commit
                .pointer("/associatedPullRequests/nodes")?
                .as_array()?;
            Some((sha.to_string(), pulls.first().and_then(graphql_pull)))
        })
        .collect()
}

fn graphql_pull(pr: &serde_json::Value) -> Option<PullRef> {
    Some(PullRef {
        number: pr.get("number")?.as_u64()?,
        title: text(pr, "title"),
        author: graphql_author(pr),
        url: text(pr, "url"),
    })
}

fn graphql_author(pr: &serde_json::Value) -> String {
    let login = pr
        .pointer("/author/login")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    match pr.pointer("/author/__typename").and_then(|v| v.as_str()) {
        Some("Bot") => format!("{login}[bot]"),
        _ => login.to_string(),
    }
}

pub fn parse_pull(pr: &serde_json::Value) -> Option<PullRef> {
    Some(PullRef {
        number: pr.get("number")?.as_u64()?,
        title: text(pr, "title"),
        author: pr
            .pointer("/user/login")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        url: text(pr, "html_url"),
    })
}

fn text(node: &serde_json::Value, key: &str) -> String {
    node.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Builds {
    pub repo: String,
    pub branch: String,
    pub builds: Vec<Build>,
}
