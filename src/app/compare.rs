use std::time::{Duration, SystemTime};

use crate::model::deployed::Comparison;
use crate::model::history::UNKNOWN_COMMIT;
use crate::sources::failure::{Failure, FailureKind};

use super::{App, Request};

const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);
const BACKOFF_SECS: [u64; 6] = [0, 60, 120, 240, 480, 900];
const UNKNOWN: [&str; 2] = [UNKNOWN_COMMIT, "Could not resolve to a Repository"];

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
    failures: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub(in crate::app) anchor: String,
    oldest: String,
    pub(in crate::app) comparison: Comparison,
}

impl Answered {
    fn settled(&self) -> bool {
        matches!(self.comparison, Comparison::TooFar | Comparison::OffBranch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Retry {
    Refresh { not_before: SystemTime },
    Never { oldest: String },
}

impl App {
    pub(super) fn ask_compares(&mut self) {
        let needs: Vec<(CompareKey, Option<CompareAsk>)> = (0..self.deployed.tabs().len())
            .flat_map(|tab| self.compare_needs(tab))
            .collect();
        self.compares.retain(|key, compared| {
            compared.asking.is_some() || needs.iter().any(|(needed, _)| needed == key)
        });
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
            let due = match &compared.failed {
                None => true,
                Some(Retry::Never { oldest }) => *oldest != ask.oldest,
                Some(Retry::Refresh { .. }) => false,
            };
            if due {
                compared.failed = None;
                compared.asking = Some(ask.clone());
                self.outbox.push(Request::Compare(ask));
                return;
            }
        }
    }

    pub(super) fn forget_failed_compares(&mut self, tab: usize) {
        let now = self.now;
        for (key, _) in self.compare_needs(tab) {
            if let Some(compared) = self.compares.get_mut(&key)
                && matches!(compared.failed, Some(Retry::Refresh { not_before }) if now >= not_before)
            {
                compared.failed = None;
            }
        }
    }

    pub(super) fn retry_compares(&mut self) {
        for compared in self.compares.values_mut() {
            compared.failed = None;
            compared.failures = 0;
            if compared.answer.as_ref().is_some_and(Answered::settled) {
                compared.answer = None;
            }
        }
        self.ask_compares();
    }

    pub(super) fn resume_compares(&mut self) {
        if self
            .compares_paused_until
            .is_some_and(|until| self.now >= until)
        {
            self.compares_paused_until = None;
            self.ask_compares();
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
                compared.failures = 0;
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
            Err(failure) if failure.kind() == FailureKind::RateLimited => {
                let floor = self.now + RATE_LIMIT_PAUSE;
                self.compares_paused_until =
                    Some(failure.resets_at().map_or(floor, |reset| reset.max(floor)));
            }
            Err(failure) if UNKNOWN.iter().any(|said| failure.message().contains(said)) => {
                compared.failed = Some(Retry::Never { oldest: ask.oldest });
            }
            Err(_) => {
                let wait = BACKOFF_SECS[compared.failures.min(BACKOFF_SECS.len() - 1)];
                compared.failures += 1;
                compared.failed = Some(Retry::Refresh {
                    not_before: self.now + Duration::from_secs(wait),
                });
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
                    .is_none_or(|answer| {
                        !answer.settled() && context.position(&answer.oldest).is_none()
                    });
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
