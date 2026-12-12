use std::collections::HashMap;
use std::time::SystemTime;

use serde_json::Value;

use crate::model::deployed::Comparison;
use crate::model::prs::parse_timestamp;

pub const UNKNOWN_COMMIT: &str = "GitHub does not know commit";

#[derive(Debug, Clone, Default)]
pub struct FirstParents {
    base: String,
    oldest: String,
    base_date: Option<SystemTime>,
    commits: HashMap<String, Commit>,
    after: Option<String>,
}

#[derive(Debug, Clone)]
struct Commit {
    parent: Option<String>,
    date: Option<SystemTime>,
}

impl FirstParents {
    pub fn new(base: &str, oldest: &str) -> Self {
        Self {
            base: base.to_ascii_lowercase(),
            oldest: oldest.to_ascii_lowercase(),
            ..Self::default()
        }
    }

    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }

    pub fn read(&mut self, page: &Value) -> Result<(), String> {
        let repository = page
            .pointer("/data/repository")
            .filter(|value| !value.is_null())
            .ok_or("unexpected history from GitHub: no repository")?;
        let base = repository
            .get("base")
            .filter(|value| !value.is_null())
            .ok_or_else(|| unknown(&self.base))?;
        self.base_date = base
            .get("committedDate")
            .and_then(Value::as_str)
            .and_then(parse_timestamp);
        let history = repository
            .pointer("/oldest/history")
            .ok_or_else(|| unknown(&self.oldest))?;
        for node in history
            .get("nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(oid) = node.get("oid").and_then(Value::as_str) else {
                continue;
            };
            self.commits.insert(
                oid.to_string(),
                Commit {
                    parent: node
                        .pointer("/parents/nodes/0/oid")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    date: node
                        .get("committedDate")
                        .and_then(Value::as_str)
                        .and_then(parse_timestamp),
                },
            );
        }
        self.after = history
            .get("pageInfo")
            .filter(|info| info.get("hasNextPage").and_then(Value::as_bool) == Some(true))
            .and_then(|info| info.get("endCursor"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(())
    }

    pub fn comparison(&self) -> Option<Comparison> {
        let mut at = self.oldest.as_str();
        let mut by = 0;
        let mut since = None;
        loop {
            if at == self.base {
                return Some(Comparison::Behind { by, since });
            }
            let Some(commit) = self.commits.get(at) else {
                return self.after.is_none().then_some(Comparison::OffBranch);
            };
            if commit
                .date
                .zip(self.base_date)
                .is_some_and(|(date, base)| date < base)
            {
                return Some(if by == 0 {
                    Comparison::Newer
                } else {
                    Comparison::OffBranch
                });
            }
            by += 1;
            since = commit.date;
            let Some(parent) = commit.parent.as_deref() else {
                return Some(Comparison::OffBranch);
            };
            at = parent;
        }
    }
}

fn unknown(sha: &str) -> String {
    format!("{UNKNOWN_COMMIT} {}", sha.get(..8).unwrap_or(sha))
}
