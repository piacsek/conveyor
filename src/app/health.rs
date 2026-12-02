use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::model::health::{Period, Pull, bars, last_kick, step};
use crate::sources::failure::Failure;

use super::{Action, App, Mode, Stage, StageView};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HealthKey {
    pub repo: String,
    pub period: Period,
    pub since: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Progress(usize, usize),
    Read(Result<Vec<Pull>, Failure>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Loading { done: usize, total: usize },
    Ready { pulls: Vec<Pull>, at: SystemTime },
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthView {
    pub key: HealthKey,
    pub bar: Option<usize>,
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
        self.show_period(repo, Period::Today)
    }

    fn show_period(&mut self, repo: String, period: Period) -> Action {
        let key = HealthKey {
            repo,
            period,
            since: period.start(self.now, self.utc_offset_secs),
        };
        self.mode = Mode::Health(HealthView {
            key: key.clone(),
            bar: None,
        });
        if self.health.contains_key(&key) {
            return Action::Continue;
        }
        self.read_health(key)
    }

    fn read_health(&mut self, key: HealthKey) -> Action {
        self.health
            .insert(key.clone(), Reading::Loading { done: 0, total: 0 });
        Action::Health(key)
    }

    pub fn receive_health(&mut self, key: HealthKey, news: News) {
        match news {
            News::Progress(done, total) => {
                if let Some(Reading::Loading { .. }) = self.health.get(&key) {
                    self.health.insert(key, Reading::Loading { done, total });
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
        }
    }

    pub(super) fn health_key(&mut self, key: KeyEvent) -> Action {
        let Mode::Health(view) = &self.mode else {
            return Action::Continue;
        };
        let view = view.clone();
        match key.code {
            KeyCode::Esc if view.bar.is_some() => self.select_bar(None),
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
                    return self.show_period(view.key.repo, Period::ALL[next]);
                }
            }
            KeyCode::Char('r') => {
                if !matches!(self.health.get(&view.key), Some(Reading::Loading { .. })) {
                    return self.read_health(view.key);
                }
            }
            KeyCode::Char('h') => {
                let bar = match view.bar {
                    Some(bar) => Some(bar.saturating_sub(1)),
                    None => self.bar_of_now(&view.key),
                };
                self.select_bar(bar);
            }
            KeyCode::Char('l') => {
                let now = self.bar_of_now(&view.key);
                let bar = match view.bar {
                    Some(bar) => now.map(|now| (bar + 1).min(now)),
                    None => now,
                };
                self.select_bar(bar);
            }
            KeyCode::Char('b') => return self.open_kick(&view),
            _ => {}
        }
        Action::Continue
    }

    fn select_bar(&mut self, bar: Option<usize>) {
        if let Mode::Health(view) = &mut self.mode {
            view.bar = bar;
        }
    }

    fn open_kick(&mut self, view: &HealthView) -> Action {
        let Some(Reading::Ready { pulls, .. }) = self.health.get(&view.key) else {
            self.notice = Some("still reading the merge queue's history".to_string());
            return Action::Continue;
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

    pub fn health_span(&self, view: &HealthView) -> (SystemTime, SystemTime) {
        let end = view.key.since + self.health_length(&view.key);
        match (view.bar, self.health_step(&view.key)) {
            (Some(bar), Some(step)) => {
                let from = view.key.since + step * u32::try_from(bar).unwrap_or(u32::MAX);
                (from, (from + step).min(end))
            }
            _ => (view.key.since, end),
        }
    }
}
