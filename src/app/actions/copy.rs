use std::collections::HashSet;
use std::time::SystemTime;

use crate::app::Context;
use crate::model::builds::Build;
use crate::model::deployed::Deployment;
use crate::text::age;

use super::{Choice, Offer, offer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub env: String,
    pub merges: Vec<String>,
    pub since: Option<SystemTime>,
}

impl Missing {
    pub(in crate::app) fn markdown(&self, now: SystemTime) -> String {
        let age = self
            .since
            .map(|since| format!(" ({})", age(since, now)))
            .unwrap_or_default();
        let mut text = format!(
            "{} is {} behind main{age}:\n",
            self.env,
            merges(self.merges.len())
        );
        for merge in &self.merges {
            text.push_str(merge);
            text.push('\n');
        }
        text
    }

    pub(in crate::app) fn notice(&self) -> String {
        format!(
            "copied {} {} is missing",
            merges(self.merges.len()),
            self.env
        )
    }
}

pub(in crate::app) fn copy_offer(row: &Deployment, context: &Context) -> Offer {
    let env = &row.env;
    let loaded = context.deploy_builds().column.all().len();
    let choice = match context.listed_behind(row) {
        None if loaded == 0 => Err("Main builds is still loading".to_string()),
        None if context.behind_main(row).is_some() => {
            Err(format!("{env} is older than the last {loaded} builds"))
        }
        None => Err(format!("{env}'s build is not in Main builds")),
        Some(0) => Err(format!("{env} is at main, nothing to copy")),
        Some(behind) => {
            let repo = context.deploy_repo();
            let mut seen = HashSet::new();
            Ok(Choice::Copy(Missing {
                env: env.clone(),
                merges: context.deploy_builds().column.all()[..behind]
                    .iter()
                    .filter(|build| seen.insert(build.sha.as_str()))
                    .map(|build| line(build, repo.as_deref()))
                    .collect(),
                since: context.missing_since(row),
            }))
        }
    };
    offer('c', "copy missing", choice)
}

fn line(build: &Build, repo: Option<&str>) -> String {
    match (build.pull_request(repo), &build.pull) {
        (Some((number, url)), Some(pull)) => {
            format!("- [#{number} {}]({url}) ({})", pull.title, pull.author)
        }
        (Some((number, url)), None) => {
            let suffix = format!(" (#{number})");
            let title = build.title.strip_suffix(&suffix).unwrap_or(&build.title);
            format!("- [#{number} {title}]({url}) ({})", build.actor)
        }
        (None, _) => format!(
            "- {} ({})",
            build.title,
            build.sha.chars().take(8).collect::<String>()
        ),
    }
}

fn merges(count: usize) -> String {
    match count {
        1 => "1 merge".to_string(),
        count => format!("{count} merges"),
    }
}
