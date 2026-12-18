use std::fmt;
use std::time::{Duration, SystemTime};

use crate::config::MergeMethod;
use crate::model::health::{self, Event};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    #[default]
    None,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckConclusion {
    Success,
    Failure,
    Pending,
    Skipped,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Check {
    pub name: String,
    pub conclusion: CheckConclusion,
    pub url: String,
    pub started_at: Option<SystemTime>,
    pub completed_at: Option<SystemTime>,
    pub run_id: Option<u64>,
    pub run_finished: bool,
    pub newer_run_running: bool,
    pub awaiting_approval: bool,
    pub run_awaits_approval: bool,
}

impl Check {
    pub fn took(&self, now: SystemTime) -> Option<Duration> {
        if self.conclusion == CheckConclusion::Skipped {
            return None;
        }
        let started = self.started_at?;
        self.completed_at
            .unwrap_or(now)
            .duration_since(started)
            .ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
    #[default]
    None,
    Unknown,
}

impl fmt::Display for ReviewDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Approved => "approved",
            Self::ChangesRequested => "changes requested",
            Self::ReviewRequired => "review required",
            Self::None => "—",
            Self::Unknown => "?",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusChange {
    Ready,
    Draft,
    EnableAutoMerge {
        node_id: String,
        method: MergeMethod,
        head_oid: String,
    },
    DisableAutoMerge {
        node_id: String,
    },
    Dequeue {
        node_id: String,
    },
    Enqueue {
        node_id: String,
        head_oid: String,
        jump: bool,
    },
    Close,
    Approve {
        node_id: String,
        head_oid: String,
    },
}

impl StatusChange {
    pub fn lands_a_merge(&self) -> bool {
        matches!(
            self,
            Self::EnableAutoMerge { .. } | Self::Enqueue { jump: false, .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchUpdate {
    Updated,
    UpToDate,
    Conflicts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergeState {
    Clean,
    Blocked,
    Behind,
    Dirty,
    Draft,
    HasHooks,
    Unstable,
    #[default]
    Unknown,
}

impl fmt::Display for MergeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Clean => "clean",
            Self::Blocked => "blocked",
            Self::Behind => "behind",
            Self::Dirty => "dirty",
            Self::Draft => "draft",
            Self::HasHooks => "has hooks",
            Self::Unstable => "unstable",
            Self::Unknown => "—",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrState {
    #[default]
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub repo: String,
    pub head_ref: String,
    pub base_ref: String,
    pub cross_repository: bool,
    pub head_oid: String,
    pub is_draft: bool,
    pub state: PrState,
    pub checks: CheckState,
    pub checks_detail: Vec<Check>,
    pub review: ReviewDecision,
    pub approvers: Vec<String>,
    pub changes_requested: bool,
    pub merge_state: MergeState,
    pub additions: u64,
    pub deletions: u64,
    pub queue_position: Option<u64>,
    pub updated_at: Option<SystemTime>,
    pub node_id: String,
    pub auto_merge: bool,
    pub can_enable_auto_merge: bool,
    pub can_disable_auto_merge: bool,
    pub merge_queue_enabled: bool,
    pub viewer_did_author: bool,
    pub viewer_approved_oid: Option<String>,
    pub queue_event: Option<Event>,
    pub page: usize,
}

impl PullRequest {
    pub fn checks_failures_first(&self) -> Vec<&Check> {
        let mut checks: Vec<&Check> = self.checks_detail.iter().collect();
        checks.sort_by_key(|check| match check.conclusion {
            CheckConclusion::Failure => 0,
            CheckConclusion::Pending => 1,
            CheckConclusion::Unknown => 2,
            CheckConclusion::Success => 3,
            CheckConclusion::Skipped => 4,
        });
        checks
    }

    pub fn rerunnable_runs(&self) -> Vec<u64> {
        let mut runs: Vec<u64> = Vec::new();
        for check in &self.checks_detail {
            let Some(run) = check.run_id else {
                continue;
            };
            if check.conclusion == CheckConclusion::Failure
                && check.run_finished
                && !check.newer_run_running
                && !runs.contains(&run)
            {
                runs.push(run);
            }
        }
        runs
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prs {
    pub prs: Vec<PullRequest>,
    pub total: usize,
    pub more: bool,
    pub pages: usize,
    pub failure: Option<crate::sources::failure::Failure>,
}

pub fn page(value: &serde_json::Value) -> (Option<usize>, Option<String>) {
    let search = value.pointer("/data/search");
    let total = search
        .and_then(|search| search.get("issueCount"))
        .and_then(serde_json::Value::as_u64)
        .and_then(|total| usize::try_from(total).ok());
    let next = search
        .and_then(|search| search.get("pageInfo"))
        .filter(|info| info.get("hasNextPage") == Some(&serde_json::Value::Bool(true)))
        .and_then(|info| info.get("endCursor"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    (total, next)
}

pub fn parse(value: &serde_json::Value) -> Result<Vec<PullRequest>, String> {
    let nodes = value
        .pointer("/data/search/nodes")
        .and_then(|nodes| nodes.as_array())
        .ok_or_else(|| "gh response has no data.search.nodes".to_string())?;
    Ok(nodes.iter().filter_map(parse_pull_request).collect())
}

fn parse_pull_request(node: &serde_json::Value) -> Option<PullRequest> {
    let number = node.get("number")?.as_u64()?;
    let rollup = node.get("statusCheckRollup").filter(|v| !v.is_null());
    let checks_detail: Vec<Check> = rollup
        .and_then(|r| r.pointer("/contexts/nodes"))
        .and_then(|v| v.as_array())
        .map(|contexts| newest_checks(contexts))
        .unwrap_or_default();
    Some(PullRequest {
        number,
        title: text(node, "title"),
        url: text(node, "url"),
        repo: node
            .pointer("/repository/nameWithOwner")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        head_ref: text(node, "headRefName"),
        base_ref: text(node, "baseRefName"),
        cross_repository: flag(node, "isCrossRepository"),
        head_oid: text(node, "headRefOid"),
        is_draft: node
            .get("isDraft")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        state: match node.get("state").and_then(|v| v.as_str()) {
            Some("MERGED") => PrState::Merged,
            Some("CLOSED") => PrState::Closed,
            _ => PrState::Open,
        },
        checks: overall(&checks_detail).unwrap_or_else(|| {
            rollup.map_or(CheckState::None, |r| {
                check_state(r.get("state").and_then(|v| v.as_str()))
            })
        }),
        checks_detail,
        review: review_decision(node.get("reviewDecision")),
        approvers: approvers(node),
        changes_requested: latest_reviews(node).any(|review| {
            review.get("state").and_then(|v| v.as_str()) == Some("CHANGES_REQUESTED")
        }),
        merge_state: merge_state(node.get("mergeStateStatus").and_then(|v| v.as_str())),
        additions: node.get("additions").and_then(|v| v.as_u64()).unwrap_or(0),
        deletions: node.get("deletions").and_then(|v| v.as_u64()).unwrap_or(0),
        queue_position: node
            .pointer("/mergeQueueEntry/position")
            .and_then(|v| v.as_u64()),
        updated_at: node
            .get("updatedAt")
            .and_then(|v| v.as_str())
            .and_then(parse_timestamp),
        node_id: text(node, "id"),
        auto_merge: node.get("autoMergeRequest").is_some_and(|v| v.is_object()),
        can_enable_auto_merge: flag(node, "viewerCanEnableAutoMerge"),
        can_disable_auto_merge: flag(node, "viewerCanDisableAutoMerge"),
        merge_queue_enabled: flag(node, "isMergeQueueEnabled"),
        viewer_did_author: flag(node, "viewerDidAuthor"),
        viewer_approved_oid: node
            .get("viewerLatestReview")
            .filter(|review| review.get("state").and_then(|v| v.as_str()) == Some("APPROVED"))
            .and_then(|review| review.pointer("/commit/oid"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
        queue_event: node
            .pointer("/timelineItems/nodes")
            .and_then(|v| v.as_array())
            .and_then(|nodes| nodes.last())
            .and_then(health::event),
        page: 0,
    })
}

fn latest_reviews(node: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    node.pointer("/latestOpinionatedReviews/nodes")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
}

fn approvers(node: &serde_json::Value) -> Vec<String> {
    latest_reviews(node)
        .filter(|review| review.get("state").and_then(|v| v.as_str()) == Some("APPROVED"))
        .filter_map(|review| review.pointer("/author/login")?.as_str())
        .map(str::to_string)
        .collect()
}

fn flag(node: &serde_json::Value, key: &str) -> bool {
    node.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

fn text(node: &serde_json::Value, key: &str) -> String {
    node.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn check_state(state: Option<&str>) -> CheckState {
    match state {
        Some("SUCCESS") => CheckState::Success,
        Some("FAILURE" | "ERROR") => CheckState::Failure,
        Some("PENDING" | "EXPECTED") => CheckState::Pending,
        None => CheckState::None,
        Some(_) => CheckState::Unknown,
    }
}

fn overall(checks: &[Check]) -> Option<CheckState> {
    let any = |conclusion| checks.iter().any(|check| check.conclusion == conclusion);
    if checks.is_empty() {
        None
    } else if any(CheckConclusion::Failure) {
        Some(CheckState::Failure)
    } else if any(CheckConclusion::Pending) {
        Some(CheckState::Pending)
    } else if any(CheckConclusion::Unknown) {
        Some(CheckState::Unknown)
    } else {
        Some(CheckState::Success)
    }
}

fn newest_checks(nodes: &[serde_json::Value]) -> Vec<Check> {
    let newest_runs = newest_runs(nodes);
    let running_runs = running_runs(nodes);
    let held = held_by_approval(nodes);
    let mut newest: Vec<(CheckKey, u64, Check)> = Vec::new();
    for node in nodes {
        let Some(mut check) = parse_check(node) else {
            continue;
        };
        let key = check_key(node, &check);
        if superseded(node, &key, &newest_runs) {
            continue;
        }
        check.run_finished = node
            .pointer("/checkSuite/conclusion")
            .is_some_and(|v| !v.is_null());
        check.newer_run_running = newer_run_in(node, &key, &running_runs);
        check.run_awaits_approval =
            !check.run_finished && check.run_id.is_some_and(|run| held.contains(&run));
        let id = node.get("databaseId").and_then(|v| v.as_u64()).unwrap_or(0);
        match newest.iter_mut().find(|(kept, _, _)| *kept == key) {
            Some(kept) if id > kept.1 => *kept = (key, id, check),
            Some(_) => {}
            None => newest.push((key, id, check)),
        }
    }
    told_apart(newest)
}

fn run_id(node: &serde_json::Value) -> Option<u64> {
    node.pointer("/checkSuite/workflowRun/databaseId")
        .and_then(|v| v.as_u64())
}

fn running_runs(nodes: &[serde_json::Value]) -> Vec<((String, String), u64)> {
    nodes
        .iter()
        .filter(|node| {
            node.pointer("/checkSuite/conclusion")
                .is_none_or(|v| v.is_null())
        })
        .filter_map(|node| {
            let run = run_id(node)?;
            let key = check_key(node, &Check::default());
            Some(((key.workflow, key.event), run))
        })
        .collect()
}

fn newest_runs(nodes: &[serde_json::Value]) -> Vec<((String, String), u64)> {
    let mut runs: Vec<((String, String), u64)> = Vec::new();
    for node in nodes {
        let Some(run) = run_id(node) else {
            continue;
        };
        let key = check_key(node, &Check::default());
        let group = (key.workflow, key.event);
        match runs.iter_mut().find(|(kept, _)| *kept == group) {
            Some(kept) => kept.1 = kept.1.max(run),
            None => runs.push((group, run)),
        }
    }
    runs
}

fn superseded(
    node: &serde_json::Value,
    key: &CheckKey,
    newest_runs: &[((String, String), u64)],
) -> bool {
    let cancelled = node
        .pointer("/checkSuite/conclusion")
        .and_then(|v| v.as_str())
        == Some("CANCELLED");
    if !cancelled {
        return false;
    }
    newer_run_in(node, key, newest_runs)
}

fn newer_run_in(
    node: &serde_json::Value,
    key: &CheckKey,
    newest_runs: &[((String, String), u64)],
) -> bool {
    let Some(run) = run_id(node) else {
        return false;
    };
    newest_runs.iter().any(|((workflow, event), newest)| {
        *workflow == key.workflow && *event == key.event && *newest > run
    })
}

fn told_apart(checks: Vec<(CheckKey, u64, Check)>) -> Vec<Check> {
    let labels: Vec<String> = checks
        .iter()
        .map(|(key, _, _)| {
            let CheckKey {
                workflow,
                event,
                name,
                ..
            } = key;
            let same_name = checks
                .iter()
                .filter(|(other, _, _)| other.name == *name)
                .count();
            let same_workflow = checks
                .iter()
                .filter(|(other, _, _)| other.workflow == *workflow && other.name == *name)
                .count();
            match (workflow.is_empty(), same_name, same_workflow) {
                (true, _, _) | (_, 1, _) => name.clone(),
                (_, _, 1) => format!("{workflow} / {name}"),
                _ => format!("{workflow} / {name} ({event})"),
            }
        })
        .collect();
    checks
        .into_iter()
        .zip(labels)
        .map(|((_, _, check), name)| Check { name, ..check })
        .collect()
}

#[derive(PartialEq)]
struct CheckKey {
    status_context: bool,
    workflow: String,
    event: String,
    name: String,
}

fn check_key(node: &serde_json::Value, check: &Check) -> CheckKey {
    let run = node.pointer("/checkSuite/workflowRun");
    let field = |pointer: &str| {
        run.and_then(|run| run.pointer(pointer))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    CheckKey {
        status_context: node.get("context").is_some(),
        workflow: run
            .and_then(|run| run.pointer("/workflow/name"))
            .or_else(|| node.pointer("/checkSuite/app/slug"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        event: field("/event"),
        name: check.name.clone(),
    }
}

fn parse_check(node: &serde_json::Value) -> Option<Check> {
    if let Some(name) = node.get("name").and_then(|v| v.as_str()) {
        let status = node.get("status").and_then(|v| v.as_str());
        let conclusion = node.get("conclusion").and_then(|v| v.as_str());
        return Some(Check {
            name: name.to_string(),
            conclusion: check_run_conclusion(status, conclusion),
            url: text(node, "detailsUrl"),
            started_at: timestamp(node, "startedAt"),
            completed_at: timestamp(node, "completedAt"),
            run_id: run_id(node),
            awaiting_approval: awaits_approval(status),
            ..Check::default()
        });
    }
    let context = node.get("context").and_then(|v| v.as_str())?;
    Some(Check {
        name: context.to_string(),
        conclusion: match node.get("state").and_then(|v| v.as_str()) {
            Some("SUCCESS") => CheckConclusion::Success,
            Some("FAILURE" | "ERROR") => CheckConclusion::Failure,
            Some("PENDING" | "EXPECTED") => CheckConclusion::Pending,
            _ => CheckConclusion::Unknown,
        },
        url: text(node, "targetUrl"),
        ..Check::default()
    })
}

fn awaits_approval(status: Option<&str>) -> bool {
    status == Some("WAITING")
}

fn held_by_approval(nodes: &[serde_json::Value]) -> Vec<u64> {
    let mut held: Vec<u64> = Vec::new();
    let mut running: Vec<u64> = Vec::new();
    for node in nodes {
        let open = node
            .pointer("/checkSuite/conclusion")
            .is_none_or(|v| v.is_null());
        let (Some(run), true) = (run_id(node), open) else {
            continue;
        };
        match node.get("status").and_then(|v| v.as_str()) {
            Some("COMPLETED") => {}
            status if awaits_approval(status) => held.push(run),
            _ => running.push(run),
        }
    }
    held.retain(|run| !running.contains(run));
    held
}

fn check_run_conclusion(status: Option<&str>, conclusion: Option<&str>) -> CheckConclusion {
    match (status, conclusion) {
        (Some("COMPLETED"), Some("SUCCESS" | "NEUTRAL")) => CheckConclusion::Success,
        (Some("COMPLETED"), Some("SKIPPED")) => CheckConclusion::Skipped,
        (Some("COMPLETED"), Some(_)) => CheckConclusion::Failure,
        (Some("QUEUED" | "IN_PROGRESS" | "WAITING" | "PENDING" | "REQUESTED"), _) => {
            CheckConclusion::Pending
        }
        _ => CheckConclusion::Unknown,
    }
}

fn review_decision(value: Option<&serde_json::Value>) -> ReviewDecision {
    match value.and_then(|v| v.as_str()) {
        Some("APPROVED") => ReviewDecision::Approved,
        Some("CHANGES_REQUESTED") => ReviewDecision::ChangesRequested,
        Some("REVIEW_REQUIRED") => ReviewDecision::ReviewRequired,
        Some(_) => ReviewDecision::Unknown,
        None => ReviewDecision::None,
    }
}

fn merge_state(value: Option<&str>) -> MergeState {
    match value {
        Some("CLEAN") => MergeState::Clean,
        Some("BLOCKED") => MergeState::Blocked,
        Some("BEHIND") => MergeState::Behind,
        Some("DIRTY") => MergeState::Dirty,
        Some("DRAFT") => MergeState::Draft,
        Some("HAS_HOOKS") => MergeState::HasHooks,
        Some("UNSTABLE") => MergeState::Unstable,
        _ => MergeState::Unknown,
    }
}

pub fn parse_timestamp(text: &str) -> Option<SystemTime> {
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let time = time.trim_end_matches('Z');
    let mut time = time.split(':').map(|part| part.parse::<i64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3600 + minute * 60 + second;
    Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(u64::try_from(secs).ok()?))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn timestamp(node: &serde_json::Value, key: &str) -> Option<SystemTime> {
    node.get(key)
        .and_then(|v| v.as_str())
        .and_then(parse_timestamp)
}
