use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::model::health::{Period, Pull, bars, last_kick, step};
use crate::sources::failure::Failure;
use crate::sources::health::Progress;

use super::{Action, App, Mode, Stage, StageView};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HealthKey {
    pub repo: String,
    pub period: Period,
    pub since: SystemTime,
}

#[derive(Debug, Default)]
pub struct HealthAsked(Mutex<HashMap<HealthKey, u64>>);

impl HealthAsked {
    pub fn add(&self, key: &HealthKey) {
        if let Ok(mut asked) = self.0.lock() {
            *asked.entry(key.clone()).or_default() += 1;
        }
    }

    pub fn count(&self, key: &HealthKey) -> u64 {
        self.0
            .lock()
            .ok()
            .and_then(|asked| asked.get(key).copied())
            .unwrap_or_default()
    }
}

impl HealthKey {
    pub fn until(&self, offset_secs: i32) -> Option<SystemTime> {
        self.period
            .closed()
            .then(|| self.period.end(self.since, offset_secs))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Progress(Progress),
    Read(Result<Vec<Pull>, Failure>),
    Abandoned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Loading {
        done: usize,
        total: usize,
        waiting: bool,
    },
    Ready {
        pulls: Vec<Pull>,
        at: SystemTime,
    },
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthView {
    pub key: HealthKey,
    pub bar: Option<usize>,
    pub rate: bool,
    pub asking: bool,
}

impl App {
    pub(super) fn open_health(&mut self) -> Action {
        if self.focus != Stage::Queue {
            self.notice = Some("H opens from the Merge queue column".to_string());
            return Action::Continue;
        }
        let tab = self.queue.active_tab();
        let repo = self
            .queue
            .repo()
            .map(str::to_string)
            .or_else(|| self.config.repo.get(tab).map(|repo| repo.name.clone()));
        let Some(repo) = repo else {
            self.notice = Some("the merge queue has not loaded yet".to_string());
            return Action::Continue;
        };
        if self.queue.absent() {
            self.notice = Some(format!("{repo} has no merge queue"));
            return Action::Continue;
        }
        self.show_period(repo, Period::Today, false)
    }

    fn show_period(&mut self, repo: String, period: Period, rate: bool) -> Action {
        let key = HealthKey {
            repo,
            period,
            since: period.start(self.now, self.utc_offset_secs),
        };
        self.mode = Mode::Health(HealthView {
            key: key.clone(),
            bar: None,
            rate,
            asking: false,
        });
        match self.health.get(&key) {
            Some(Reading::Loading { .. }) => {
                self.mark_latest(&key);
                Action::Continue
            }
            Some(_) => Action::Continue,
            None => self.read_health(key),
        }
    }

    fn read_health(&mut self, key: HealthKey) -> Action {
        self.health.retain(|kept, _| {
            kept.repo != key.repo || kept.period != key.period || kept.since == key.since
        });
        self.health.insert(
            key.clone(),
            Reading::Loading {
                done: 0,
                total: 0,
                waiting: false,
            },
        );
        self.mark_latest(&key);
        self.health_asked.add(&key);
        Action::Health(key)
    }

    fn mark_latest(&self, key: &HealthKey) {
        if let Ok(mut latest) = self.health_latest.lock() {
            *latest = Some(key.clone());
        }
    }

    pub fn receive_health(&mut self, key: HealthKey, news: News) -> Option<HealthKey> {
        match news {
            News::Progress(Progress {
                done,
                total,
                waiting,
            }) => {
                if let Some(Reading::Loading { .. }) = self.health.get(&key) {
                    self.health.insert(
                        key,
                        Reading::Loading {
                            done,
                            total,
                            waiting,
                        },
                    );
                }
            }
            News::Read(Ok(pulls)) => {
                self.health.insert(
                    key,
                    Reading::Ready {
                        pulls,
                        at: self.now,
                    },
                );
            }
            News::Read(Err(failure)) => {
                self.health.insert(key, Reading::Failed(failure));
            }
            News::Abandoned => {
                if !matches!(self.health.get(&key), Some(Reading::Loading { .. })) {
                    return None;
                }
                if matches!(&self.mode, Mode::Health(view) if view.key == key) {
                    self.health.insert(
                        key.clone(),
                        Reading::Loading {
                            done: 0,
                            total: 0,
                            waiting: false,
                        },
                    );
                    self.mark_latest(&key);
                    return Some(key);
                }
                self.health.remove(&key);
            }
        }
        None
    }

    pub(super) fn health_key(&mut self, key: KeyEvent) -> Action {
        let Mode::Health(view) = &self.mode else {
            return Action::Continue;
        };
        let view = view.clone();
        if view.asking {
            self.set_asking(false);
            if key.code == KeyCode::Char('y') {
                let Action::Health(key) = self.read_health(view.key) else {
                    return Action::Continue;
                };
                return Action::RereadHealth(key);
            }
            return Action::Continue;
        }
        match key.code {
            KeyCode::Esc if self.health_bar(&view).is_some() => self.select_bar(None),
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Left | KeyCode::Right => {
                let now = Period::ALL
                    .iter()
                    .position(|period| *period == view.key.period)
                    .unwrap_or(0);
                let next = if key.code == KeyCode::Left {
                    now.saturating_sub(1)
                } else {
                    (now + 1).min(Period::ALL.len() - 1)
                };
                if next != now {
                    return self.show_period(view.key.repo, Period::ALL[next], view.rate);
                }
            }
            KeyCode::Char('r') => {
                if !matches!(self.health.get(&view.key), Some(Reading::Loading { .. })) {
                    return self.read_health(view.key);
                }
            }
            KeyCode::Char('R') => {
                if !matches!(self.health.get(&view.key), Some(Reading::Loading { .. })) {
                    self.set_asking(true);
                }
            }
            KeyCode::Char('h') | KeyCode::Char('l') if self.ready(&view.key) => {
                let now = self.bar_of_now(&view.key);
                let bar = match (self.health_bar(&view), key.code) {
                    (Some(bar), KeyCode::Char('h')) => Some(bar.saturating_sub(1)),
                    (Some(bar), _) => now.map(|now| (bar + 1).min(now)),
                    (None, _) => now,
                };
                self.select_bar(bar);
            }
            KeyCode::Char('b') => return self.open_kick(&view),
            KeyCode::Char('t') => {
                if let Mode::Health(view) = &mut self.mode {
                    view.rate = !view.rate;
                }
            }
            _ => {}
        }
        Action::Continue
    }

    fn set_asking(&mut self, asking: bool) {
        if let Mode::Health(view) = &mut self.mode {
            view.asking = asking;
        }
    }

    fn select_bar(&mut self, bar: Option<usize>) {
        if let Mode::Health(view) = &mut self.mode {
            view.bar = bar;
        }
    }

    fn open_kick(&mut self, view: &HealthView) -> Action {
        let pulls = match self.health.get(&view.key) {
            Some(Reading::Ready { pulls, .. }) => pulls,
            Some(Reading::Failed(_)) => {
                self.notice =
                    Some("could not read the merge queue's history; r reads it again".to_string());
                return Action::Continue;
            }
            _ => {
                self.notice = Some("still reading the merge queue's history".to_string());
                return Action::Continue;
            }
        };
        let (from, to) = self.health_span(view);
        match last_kick(pulls, from, to) {
            Some(pull) => {
                let url = pull.url.clone();
                self.open(url)
            }
            None => {
                self.notice = Some("no pull request was kicked then".to_string());
                Action::Continue
            }
        }
    }

    pub fn health_step(&self, key: &HealthKey) -> Option<Duration> {
        step(self.health_length(key), usize::from(self.health_plot))
    }

    pub fn health_length(&self, key: &HealthKey) -> Duration {
        key.period
            .end(key.since, self.utc_offset_secs)
            .duration_since(key.since)
            .unwrap_or_default()
    }

    fn bar_of_now(&self, key: &HealthKey) -> Option<usize> {
        let step = self.health_step(key)?;
        let elapsed = self.now.duration_since(key.since).unwrap_or_default();
        let last = bars(self.health_length(key), step).saturating_sub(1);
        let bar = usize::try_from(elapsed.as_secs() / step.as_secs().max(1)).unwrap_or(last);
        Some(bar.min(last))
    }

    fn ready(&self, key: &HealthKey) -> bool {
        matches!(self.health.get(key), Some(Reading::Ready { .. }))
    }

    pub fn health_bar(&self, view: &HealthView) -> Option<usize> {
        if !self.ready(&view.key) {
            return None;
        }
        let now = self.bar_of_now(&view.key)?;
        view.bar.map(|bar| bar.min(now))
    }

    pub fn health_span(&self, view: &HealthView) -> (SystemTime, SystemTime) {
        let end = view.key.since + self.health_length(&view.key);
        match (self.health_bar(view), self.health_step(&view.key)) {
            (Some(bar), Some(step)) => {
                let from = view.key.since + step * u32::try_from(bar).unwrap_or(u32::MAX);
                (from, (from + step).min(end))
            }
            _ => (view.key.since, end),
        }
    }
}
