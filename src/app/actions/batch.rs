use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, Mode, Request, Row, Stage};
use crate::config::UpdateMethod;
use crate::model::prs::StatusChange;

use super::Choice;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMenu {
    pub keys: Vec<u64>,
    pub lines: Vec<BatchLine>,
    pub closing: bool,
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
    keys: Vec<u64>,
    skipped: Vec<String>,
}

const LETTERS: [char; 7] = ['m', 'u', 'f', 'a', 'v', 't', 'x'];

impl App {
    pub(in crate::app) fn ask_batch(&mut self) -> bool {
        let keys = self.selected_pulls();
        if self.focus != Stage::Prs || keys.len() < 2 {
            return false;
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
            closing: false,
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
        if menu.closing {
            if letter == Some('y') {
                return self.run_batch('x', &menu.keys);
            }
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        }
        let Some(line) = menu.lines.iter().find(|line| Some(line.key) == letter) else {
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        };
        if line.key == 'x' && line.count > 0 {
            self.mode = Mode::Batch(BatchMenu {
                closing: true,
                ..menu
            });
            return Action::Continue;
        }
        self.run_batch(line.key, &menu.keys)
    }

    pub(in crate::app) fn settle_batch(&mut self) {
        let Some(batch) = &self.batch else {
            return;
        };
        if batch
            .keys
            .iter()
            .any(|key| self.write_on(Stage::Prs, *key).is_some())
        {
            return;
        }
        let failed = batch
            .keys
            .iter()
            .filter(|key| self.failure_on(Stage::Prs, **key).is_some())
            .count();
        let mut notice = format!("{}: {} done", batch.action, batch.keys.len() - failed);
        if failed > 0 {
            notice.push_str(&format!(", {failed} failed"));
        }
        if let Some(first) = batch.skipped.first() {
            notice.push_str(&format!(", {} skipped ({first})", batch.skipped.len()));
        }
        self.notice = Some(notice);
        self.batch = None;
        self.clear_selection();
    }

    fn run_batch(&mut self, letter: char, keys: &[u64]) -> Action {
        let mut skipped = Vec::new();
        let mut sent = Vec::new();
        for key in keys {
            match self
                .busy_with(*key)
                .map_or_else(|| self.eligible(letter, *key), Err)
            {
                Ok(choice) => sent.push((*key, choice)),
                Err(reason) => skipped.push(reason),
            }
        }
        let action = match letter {
            'x' => "close".to_string(),
            letter => self.batch_label(letter),
        };
        self.batch = Some(Batch {
            action,
            keys: sent.iter().map(|(key, _)| *key).collect(),
            skipped,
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

    fn eligible(&self, letter: char, key: u64) -> Result<Choice, String> {
        let number = self
            .prs
            .column()
            .all()
            .iter()
            .find(|pr| pr.key() == key)
            .map(|pr| pr.number)
            .ok_or("a pull request left the list")?;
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
