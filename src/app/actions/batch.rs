use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, Mode, Request, Row, Stage};
use crate::config::UpdateMethod;
use crate::model::prs::StatusChange;

use super::{Choice, timed_out};
use crate::app::selection::Selection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMenu {
    pub keys: Vec<u64>,
    pub lines: Vec<BatchLine>,
    pub asking: Option<(char, String)>,
    pub targets: Vec<(u64, Choice)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchLine {
    pub key: char,
    pub label: String,
    pub count: usize,
}

impl BatchMenu {
    pub fn title(&self) -> String {
        format!("Manage {} pull requests", self.keys.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Batch {
    action: String,
    pending: Vec<u64>,
    done: usize,
    failed: usize,
    unsure: usize,
    skipped: Vec<String>,
    selection: Option<Selection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Done,
    Failed,
    Unsure,
}

impl Outcome {
    pub(super) fn of<T>(result: &Result<T, crate::sources::failure::Failure>, done: bool) -> Self {
        if timed_out(result) {
            Outcome::Unsure
        } else if done {
            Outcome::Done
        } else {
            Outcome::Failed
        }
    }
}

const LETTERS: [char; 7] = ['m', 'u', 'f', 'a', 'v', 't', 'x'];

impl App {
    pub(in crate::app) fn ask_batch(&mut self) -> bool {
        let keys = self.selected_pulls();
        if self.focus != Stage::Prs || keys.len() < 2 {
            return false;
        }
        if self.batch.is_some() {
            self.notice = Some("a batch is still running".to_string());
            return true;
        }
        let lines = LETTERS
            .into_iter()
            .map(|letter| BatchLine {
                key: letter,
                label: self.batch_label(letter),
                count: keys
                    .iter()
                    .filter(|key| self.eligible(letter, **key).is_ok())
                    .count(),
            })
            .collect();
        self.mode = Mode::Batch(BatchMenu {
            keys,
            lines,
            asking: None,
            targets: Vec::new(),
        });
        true
    }

    pub(in crate::app) fn batch_key(&mut self, key: KeyEvent) -> Action {
        let Mode::Batch(menu) = std::mem::take(&mut self.mode) else {
            return Action::Continue;
        };
        let letter = match key.code {
            KeyCode::Char(letter) if key.modifiers.is_empty() => Some(letter),
            _ => None,
        };
        if let Some((picked, _)) = menu.asking {
            if letter == Some('y') {
                return self.run_batch(picked, &menu.keys, &menu.targets);
            }
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        }
        let Some(line) = menu.lines.iter().find(|line| Some(line.key) == letter) else {
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        };
        let picked = line.key;
        let targets: Vec<(u64, Choice)> = menu
            .keys
            .iter()
            .filter_map(|key| {
                self.eligible(picked, *key)
                    .ok()
                    .map(|choice| (*key, choice))
            })
            .collect();
        if targets.is_empty() {
            return self.run_batch(picked, &menu.keys, &targets);
        }
        let question = format!("{} {} PRs? y/n", self.batch_action(picked), targets.len());
        self.mode = Mode::Batch(BatchMenu {
            asking: Some((picked, question)),
            targets,
            ..menu
        });
        Action::Continue
    }

    pub(super) fn batch_reply(&mut self, subject: u64, outcome: Outcome) {
        let Some(batch) = &mut self.batch else {
            return;
        };
        let Some(at) = batch.pending.iter().position(|key| *key == subject) else {
            return;
        };
        batch.pending.remove(at);
        match outcome {
            Outcome::Done => batch.done += 1,
            Outcome::Failed => batch.failed += 1,
            Outcome::Unsure => batch.unsure += 1,
        }
        self.settle_batch();
    }

    fn settle_batch(&mut self) {
        let Some(batch) = self.batch.take_if(|batch| batch.pending.is_empty()) else {
            return;
        };
        let mut notice = format!("{}: {} done", batch.action, batch.done);
        if batch.failed > 0 {
            notice.push_str(&format!(", {} failed", batch.failed));
        }
        if batch.unsure > 0 {
            notice.push_str(&format!(", {} unsure", batch.unsure));
        }
        if let Some(first) = batch.skipped.first() {
            notice.push_str(&format!(", {} skipped ({first})", batch.skipped.len()));
        }
        self.notice = Some(notice);
        if self.selection == batch.selection {
            self.clear_selection();
        }
    }

    fn run_batch(&mut self, letter: char, keys: &[u64], targets: &[(u64, Choice)]) -> Action {
        let mut skipped = Vec::new();
        let mut sent = Vec::new();
        for key in keys {
            if let Some(busy) = self.busy_with(*key) {
                skipped.push(busy);
                continue;
            }
            let then = targets
                .iter()
                .find(|(target, _)| target == key)
                .map(|(_, choice)| choice);
            match (self.eligible(letter, *key), then) {
                (Ok(now), Some(then)) if &now == then => sent.push((*key, now)),
                (Err(reason), None) => skipped.push(reason),
                _ => skipped.push(self.number_of(*key).map_or_else(
                    || "a pull request left the list".to_string(),
                    |number| format!("#{number} changed"),
                )),
            }
        }
        self.batch = Some(Batch {
            action: self.batch_action(letter),
            pending: sent.iter().map(|(key, _)| *key).collect(),
            done: 0,
            failed: 0,
            unsure: 0,
            skipped,
            selection: self.selection.clone(),
        });
        for (key, choice) in sent {
            let action = match choice {
                Choice::Merge(target) => self.send_merge(target),
                Choice::Update(target) => self.send_update(target),
                Choice::Rerun(rerun) => self.send_rerun_on(key, rerun),
                Choice::Status(target) => self.send_status(target),
                _ => Action::Continue,
            };
            if let Some(request) = request(action) {
                self.outbox.push(request);
            }
        }
        self.settle_batch();
        Action::Continue
    }

    fn batch_action(&self, letter: char) -> String {
        match letter {
            'x' => "close".to_string(),
            letter => self.batch_label(letter),
        }
    }

    fn number_of(&self, key: u64) -> Option<u64> {
        self.prs
            .column()
            .all()
            .iter()
            .find(|pr| pr.key() == key)
            .map(|pr| pr.number)
    }

    fn eligible(&self, letter: char, key: u64) -> Result<Choice, String> {
        let number = self.number_of(key).ok_or("a pull request left the list")?;
        let offers = self
            .prs
            .offers_on(key, &self.context())
            .map_err(|reason| about(number, reason))?;
        match offers.into_iter().find(|offer| offer.key == letter) {
            Some(offer) => match offer.choice {
                Ok(choice) if intends(letter, &choice) => Ok(choice),
                Ok(_) if letter == 'a' => Err(format!("#{number} merges automatically already")),
                Ok(_) if letter == 't' => Err(format!("#{number} is not a draft")),
                Ok(_) => Err(format!("#{number} changed")),
                Err(reason) => Err(about(number, reason)),
            },
            None => Err(format!("#{number} changed")),
        }
    }

    fn batch_label(&self, letter: char) -> String {
        match letter {
            'm' => "merge",
            'u' => match self.config.prs.update_method {
                UpdateMethod::Merge => "update branch",
                UpdateMethod::Rebase => "rebase branch",
            },
            'f' => "rerun failed jobs",
            'a' => "enable auto-merge",
            'v' => "approve",
            't' => "mark ready",
            _ => "close PRs",
        }
        .to_string()
    }
}

fn intends(letter: char, choice: &Choice) -> bool {
    match (letter, choice) {
        ('m', Choice::Merge(_)) | ('u', Choice::Update(_)) | ('f', Choice::Rerun(_)) => true,
        (letter, Choice::Status(target)) => matches!(
            (letter, &target.change),
            ('m', StatusChange::Enqueue { jump: false, .. })
                | ('a', StatusChange::EnableAutoMerge { .. })
                | ('v', StatusChange::Approve { .. })
                | ('t', StatusChange::Ready)
                | ('x', StatusChange::Close)
        ),
        _ => false,
    }
}

fn about(number: u64, reason: String) -> String {
    if reason.contains(&format!("#{number}")) {
        reason
    } else {
        format!("#{number} {reason}")
    }
}

fn request(action: Action) -> Option<Request> {
    match action {
        Action::Merge(target) => Some(Request::Merge(target)),
        Action::UpdateBranch(target) => Some(Request::UpdateBranch(target)),
        Action::ChangeStatus(target) => Some(Request::ChangeStatus(target)),
        Action::Rerun { repo, run_ids } => Some(Request::Rerun { repo, run_ids }),
        _ => None,
    }
}
