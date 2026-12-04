use std::time::Duration;

use crate::model::deployed::Comparison;
use crate::sources::failure::{Failure, FailureKind};

use super::{App, Request};

const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);

pub type CompareKey = (usize, String);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompareAsk {
    pub tab: usize,
    pub repo: String,
    pub base: String,
    pub oldest: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compared {
    pub(in crate::app) answer: Option<Answered>,
    asking: Option<CompareAsk>,
    failed: Option<Retry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub(in crate::app) anchor: String,
    oldest: String,
    pub(in crate::app) comparison: Comparison,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Retry {
    NextRefresh,
    Never,
}

impl App {
    pub(super) fn ask_compares(&mut self) {
        let needs: Vec<(CompareKey, Option<CompareAsk>)> = (0..self.deployed.tabs().len())
            .flat_map(|tab| self.compare_needs(tab))
            .collect();
        self.compares
            .retain(|key, _| needs.iter().any(|(needed, _)| needed == key));
        if self
            .compares_paused_until
            .is_some_and(|until| self.now < until)
            || self
                .compares
                .values()
                .any(|compared| compared.asking.is_some())
        {
            return;
        }
        for (key, ask) in needs {
            let Some(ask) = ask else { continue };
            let compared = self.compares.entry(key).or_default();
            if compared.failed.is_none() {
                compared.asking = Some(ask.clone());
                self.outbox.push(Request::Compare(ask));
                return;
            }
        }
    }

    pub(super) fn forget_failed_compares(&mut self, tab: usize) {
        for (key, _) in self.compare_needs(tab) {
            if let Some(compared) = self.compares.get_mut(&key)
                && compared.failed == Some(Retry::NextRefresh)
            {
                compared.failed = None;
            }
        }
    }

    pub(super) fn receive_compare(&mut self, ask: CompareAsk, result: Result<Comparison, Failure>) {
        self.land_compare(ask, result);
        self.ask_compares();
    }

    fn land_compare(&mut self, ask: CompareAsk, result: Result<Comparison, Failure>) {
        let anchored = self.anchor_for(&ask);
        let Some(compared) = self
            .compares
            .get_mut(&(ask.tab, ask.base.clone()))
            .filter(|compared| compared.asking.as_ref() == Some(&ask))
        else {
            return;
        };
        compared.asking = None;
        match result {
            Ok(comparison) => {
                if let Some((anchor, offset)) = anchored {
                    compared.answer = Some(Answered {
                        anchor,
                        oldest: ask.oldest,
                        comparison: match comparison {
                            Comparison::Behind { by, since } => Comparison::Behind {
                                by: offset + by,
                                since,
                            },
                            other => other,
                        },
                    });
                }
            }
            Err(failure) => {
                let unknown = ["HTTP 404", "HTTP 422"]
                    .iter()
                    .any(|status| failure.message().contains(status));
                compared.failed = Some(if unknown {
                    Retry::Never
                } else {
                    Retry::NextRefresh
                });
                if failure.kind() == FailureKind::RateLimited {
                    self.compares_paused_until = Some(self.now + RATE_LIMIT_PAUSE);
                }
            }
        }
    }

    fn compare_needs(&self, tab: usize) -> Vec<(CompareKey, Option<CompareAsk>)> {
        let context = self.context_in(tab);
        let Some(rows) = self.deployed.tabs().get(tab) else {
            return Vec::new();
        };
        rows.column
            .all()
            .iter()
            .filter_map(|row| {
                let key = context.compare_key(row)?;
                let stale = self
                    .compares
                    .get(&key)
                    .and_then(|compared| compared.answer.as_ref())
                    .is_none_or(|answer| context.position(&answer.oldest).is_none());
                let ask = (row.error.is_none() && stale)
                    .then(|| {
                        Some(CompareAsk {
                            tab: key.0,
                            repo: context.deploy_repo()?,
                            base: key.1.clone(),
                            oldest: context.deploy_builds().column.all().last()?.sha.clone(),
                        })
                    })
                    .flatten();
                Some((key, ask))
            })
            .collect()
    }

    fn anchor_for(&self, ask: &CompareAsk) -> Option<(String, usize)> {
        let all = self.builds.tab(ask.tab).column.all();
        Some((
            all.first()?.sha.clone(),
            all.iter().position(|build| build.sha == ask.oldest)?,
        ))
    }
}
