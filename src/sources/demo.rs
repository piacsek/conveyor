use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::config::{Config, DeployEnv, MergeMethod, Prs, UpdateMethod};
use crate::model::prs::{BranchUpdate, PrState, StatusChange};
use crate::sources::argocd::Argocd;
use crate::sources::failure::Failure;
use crate::sources::fetch::{HISTORY_QUERY, PRS_QUERY, QUEUE_QUERY};
use crate::sources::github::{Github, Variable};
use crate::sources::health::HEALTH_QUERY;
use crate::sources::kube::Kube;
use crate::sources::newrelic::Newrelic;

pub mod health;
mod memory;

const PRS: &str = include_str!("demo/prs.json");
const REVIEW: &str = include_str!("demo/review.json");
const QUEUE: &str = include_str!("demo/queue.json");
const RUNS: &str = include_str!("demo/runs.json");
const INFRA_RUNS: &str = include_str!("demo/infra-runs.json");
const DOCS_RUNS: &str = include_str!("demo/docs-runs.json");
const MERGE_GROUP_RUNS: &str = include_str!("demo/merge-group-runs.json");
const WORKFLOWS: &str = include_str!("demo/workflows.json");
const PULLS: &str = include_str!("demo/pulls.json");
const KUBECONFIG: &str = include_str!("demo/kubeconfig.json");
const JOBS: &str = include_str!("demo/jobs.json");
const DEPLOYMENTS: &str = include_str!("demo/deployments.json");
const PODS: &str = include_str!("demo/pods.json");
const FAILED_LOG: &str = include_str!("demo/failed.log");
const SESSIONS_LOG: &str = include_str!("demo/sessions.log");
const CONFIG: &str = include_str!("demo/config.toml");
const REPOSITORY: &str = r#"{"default_branch":"main"}"#;
const NO_COMMITS: &str = r#"{"data":{"repository":{}}}"#;
const EMPTY_QUEUE: &str = r#"{"data":{"repository":{"mergeQueue":{"url":"https://github.com/acme/infra/queue/main","entries":{"nodes":[]}}}}}"#;
const NO_PULLS: &str =
    r#"{"data":{"search":{"issueCount":0,"pageInfo":{"hasNextPage":false},"nodes":[]}}}"#;
const NO_QUEUE: &str = r#"{"data":{"repository":{"mergeQueue":null}}}"#;

pub fn config(config: Config) -> Config {
    let demo: Config = toml::from_str(CONFIG).unwrap_or_default();
    Config {
        prs: Prs {
            limit: config.prs.limit,
            ..demo.prs
        },
        repo: demo.repo,
        newrelic: demo.newrelic,
        ..config
    }
}

#[derive(Default)]
pub struct Demo;

impl Demo {
    fn answer(&self, fixture: &str) -> Result<Value, Failure> {
        let mut value: Value = serde_json::from_str(fixture)
            .map_err(|err| Failure::from(format!("demo fixture is invalid JSON: {err}")))?;
        aged(&mut value, crate::events::now());
        Ok(value)
    }

    fn environment(&self, fixture: &str, env: &DeployEnv) -> Result<String, Failure> {
        let answer = self.answer(fixture)?;
        answer
            .get(&env.deployment)
            .and_then(|deployment| deployment.get(&env.name))
            .map(Value::to_string)
            .ok_or_else(|| {
                Failure::timed_out(format!(
                    "kubectl did not answer within {}s",
                    crate::sources::kube::DEADLINE.as_secs()
                ))
            })
    }
}

fn aged(value: &mut Value, now: SystemTime) {
    match value {
        Value::String(text) => {
            if let Some(secs) = text.strip_prefix("ago:").and_then(|s| s.parse().ok()) {
                let at = chrono::DateTime::<chrono::Utc>::from(now - Duration::from_secs(secs));
                *text = at.format("%Y-%m-%dT%H:%M:%SZ").to_string();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| aged(item, now)),
        Value::Object(fields) => fields.values_mut().for_each(|field| aged(field, now)),
        _ => {}
    }
}

fn jobs(run: &str) -> String {
    let (started, finished, failed) = match run {
        "1" => (1800, Some(1560), true),
        "311" => (3600, Some(2503), true),
        "2" => (2400, None, false),
        "4" => (720, None, false),
        "312" => (95, None, false),
        "313" => (480, None, false),
        "314" => (240, None, false),
        "5" => (6000, Some(5520), false),
        "6" => (87000, Some(86700), false),
        "7" => (2400, Some(1980), false),
        "309" => (90000, Some(89070), false),
        "310" => (7200, Some(6198), false),
        "905" => (2700, Some(2280), false),
        "904" => (9000, Some(8460), false),
        "703" => (1500, Some(1260), false),
        "702" => (14400, Some(14160), false),
        _ => (100000, Some(99000), false),
    };
    let (status, conclusion, completed) = match finished {
        None => ("in_progress", "null".to_string(), "null".to_string()),
        Some(end) if failed => (
            "completed",
            "\"failure\"".to_string(),
            format!("\"ago:{end}\""),
        ),
        Some(end) => (
            "completed",
            "\"success\"".to_string(),
            format!("\"ago:{end}\""),
        ),
    };
    JOBS.replace("STATUS", status)
        .replace("CONCLUSION", &conclusion)
        .replace("COMPLETED", &completed)
        .replace("STARTED", &started.to_string())
        .replace("AUDITED", &(started - 60).to_string())
        .replace("RUN", run)
}

fn asks(vars: &[(&str, Variable)], term: &str) -> bool {
    vars.iter().any(|(name, value)| {
        *name == "q" && matches!(value, Variable::Text(query) if query.contains(term))
    })
}

fn text<'a>(vars: &'a [(&str, Variable)], name: &str) -> Option<&'a str> {
    vars.iter().find_map(|(key, value)| match value {
        Variable::Text(text) if *key == name => Some(text.as_str()),
        _ => None,
    })
}

fn paged(mut value: Value, vars: &[(&str, Variable)]) -> Value {
    let first = vars
        .iter()
        .find_map(|(key, value)| match value {
            Variable::Number(number) if *key == "first" => usize::try_from(*number).ok(),
            _ => None,
        })
        .unwrap_or(usize::MAX);
    let after: usize = text(vars, "after")
        .and_then(|cursor| cursor.parse().ok())
        .unwrap_or(0);
    if let Some(search) = value.pointer_mut("/data/search") {
        let nodes = search["nodes"].as_array().cloned().unwrap_or_default();
        let end = after.saturating_add(first).min(nodes.len());
        let page = nodes.get(after.min(end)..end).unwrap_or_default().to_vec();
        search["issueCount"] = nodes.len().into();
        search["nodes"] = Value::Array(page);
        search["pageInfo"] = serde_json::json!({
            "hasNextPage": end < nodes.len(),
            "endCursor": end.to_string(),
        });
    }
    value
}

fn history(base: &str, oldest: &str) -> Value {
    let chain: Vec<String> = std::iter::once(oldest.to_string())
        .chain((1..=10).map(|step| format!("{step:040x}")))
        .chain(std::iter::once(base.to_string()))
        .collect();
    let nodes: Vec<Value> = chain
        .windows(2)
        .enumerate()
        .map(|(step, pair)| {
            serde_json::json!({
                "oid": pair[0],
                "committedDate": format!("ago:{}", 7200 + step * 36_000),
                "parents": {"nodes": [{"oid": pair[1]}]},
            })
        })
        .collect();
    let mut value = serde_json::json!({"data": {"repository": {
        "base": {"committedDate": "ago:370000"},
        "oldest": {"history": {"pageInfo": {"hasNextPage": false}, "nodes": nodes}},
    }}});
    aged(&mut value, crate::events::now());
    value
}

fn nothing_changed() -> Failure {
    Failure::from("demo: nothing was changed".to_string())
}

fn no_fixture(what: &str) -> Failure {
    Failure::from(format!("demo: no fixture for {what}"))
}

impl Github for Demo {
    fn graphql(&self, query: &str, vars: &[(&str, Variable)]) -> Result<Value, Failure> {
        match query {
            PRS_QUERY if asks(vars, "review-requested") => Ok(paged(self.answer(REVIEW)?, vars)),
            PRS_QUERY => Ok(paged(self.answer(PRS)?, vars)),
            QUEUE_QUERY if vars.iter().any(|(_, v)| *v == Variable::from("webapp")) => {
                self.answer(QUEUE)
            }
            QUEUE_QUERY if vars.iter().any(|(_, v)| *v == Variable::from("docs")) => {
                self.answer(NO_QUEUE)
            }
            QUEUE_QUERY => self.answer(EMPTY_QUEUE),
            HEALTH_QUERY if asks(vars, "repo:acme/webapp ") => Ok(health::search(
                crate::events::now(),
                text(vars, "q").unwrap_or_default(),
                text(vars, "after"),
            )),
            HEALTH_QUERY => self.answer(NO_PULLS),
            HISTORY_QUERY => Ok(history(
                text(vars, "base").unwrap_or_default(),
                text(vars, "oldest").unwrap_or_default(),
            )),
            _ => self.answer(NO_COMMITS),
        }
    }

    fn rest(&self, path: &str) -> Result<Value, Failure> {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        match route.split('/').collect::<Vec<_>>().as_slice() {
            [_, _, _] => self.answer(REPOSITORY),
            [_, _, _, "actions", "workflows"] => self.answer(WORKFLOWS),
            [_, _, "webapp", "actions", "workflows", _, "runs"] => self.answer(RUNS),
            [_, _, "infra", "actions", "workflows", _, "runs"] => self.answer(INFRA_RUNS),
            [_, _, "docs", "actions", "workflows", _, "runs"] => self.answer(DOCS_RUNS),
            [_, _, _, "actions", "runs"] if query.contains("event=merge_group") => {
                self.answer(MERGE_GROUP_RUNS)
            }
            [_, _, _, "actions", "runs", run, "jobs"] => self.answer(&jobs(run)),
            [_, _, _, "commits", sha, "pulls"] => {
                let pulls = self.answer(PULLS)?;
                Ok(pulls.get(*sha).cloned().unwrap_or(Value::Array(vec![])))
            }
            _ => Err(no_fixture(route)),
        }
    }

    fn current_repo(&self) -> Result<String, Failure> {
        Err(no_fixture("the current repository"))
    }

    fn log_failed(&self, _repo: &str, run_id: u64, _job_id: u64) -> Result<String, Failure> {
        match run_id {
            311 => Ok(SESSIONS_LOG.to_string()),
            _ => Ok(FAILED_LOG.to_string()),
        }
    }

    fn rerun_failed(&self, _repo: &str, _run_id: u64) -> Result<(), Failure> {
        Err(nothing_changed())
    }

    fn merge(&self, _: &str, _: u64, _: MergeMethod, _: &str) -> Result<(), Failure> {
        Err(nothing_changed())
    }

    fn update_branch(&self, _: &str, _: u64, _: UpdateMethod) -> Result<BranchUpdate, Failure> {
        Err(nothing_changed())
    }

    fn change_status(&self, _: &str, _: u64, _: &StatusChange) -> Result<(), Failure> {
        Err(nothing_changed())
    }

    fn checkout(&self, _: &str, _: u64, _: Option<&Path>) -> Result<(), Failure> {
        Err(nothing_changed())
    }

    fn pr_state(&self, _: &str, _: u64) -> Result<PrState, Failure> {
        Ok(PrState::Open)
    }
}

impl Argocd for Demo {
    fn sync(&self, _app: &str) -> Result<(), Failure> {
        Err(nothing_changed())
    }
}

impl Newrelic for Demo {
    fn nrql(&self, _account_id: u64, query: &str) -> Result<String, Failure> {
        Ok(memory::answer(crate::events::now(), query))
    }
}

impl Kube for Demo {
    fn deployment(&self, env: &DeployEnv) -> Result<String, Failure> {
        self.environment(DEPLOYMENTS, env)
    }

    fn pods(&self, env: &DeployEnv, _selector: &str) -> Result<String, Failure> {
        self.environment(PODS, env)
    }

    fn kubeconfig(&self) -> Result<String, Failure> {
        Ok(KUBECONFIG.to_string())
    }
}
