use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, Stage, pull_key};
use crate::config::MergeMethod;

use super::{Choice, Outcome, WriteKind, may_have_happened};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeTarget {
    pub number: u64,
    pub repo: String,
    pub title: String,
    pub head_oid: String,
    pub method: MergeMethod,
}

impl MergeTarget {
    pub fn key(&self) -> u64 {
        pull_key(&self.repo, self.number)
    }
}

impl App {
    pub(super) fn confirm_merge(&mut self, key: KeyEvent, target: MergeTarget) -> Action {
        if key.code != KeyCode::Char('y') || !key.modifiers.is_empty() {
            self.notice = Some("merge cancelled".to_string());
            return Action::Continue;
        }
        if let Err(message) = self.reconfirm('m', target.key(), Choice::Merge(target.clone())) {
            self.notice = Some(message);
            return Action::Continue;
        }
        self.send_merge(target)
    }

    pub(super) fn send_merge(&mut self, target: MergeTarget) -> Action {
        self.start_write(target.key(), WriteKind::Merge(target.number));
        Action::Merge(target)
    }

    pub fn receive_merged(
        &mut self,
        target: &MergeTarget,
        result: &Result<(), crate::sources::failure::Failure>,
    ) -> bool {
        let number = target.number;
        let write = self.finish_write(target.key(), &WriteKind::Merge(number));
        if let Err(message) = result {
            self.fail(write, message);
        }
        self.notice = Some(match result {
            Ok(()) => format!("merge sent for #{number}"),
            Err(message) => format!("#{number}: {message}"),
        });
        let landed = may_have_happened(result);
        if landed {
            self.land(target.key());
        }
        self.watched_write_landed(target.key(), &WriteKind::Merge(number), result);
        self.batch_reply(target.key(), Outcome::of(result, result.is_ok()));
        landed
    }

    pub(super) fn land(&mut self, key: u64) {
        let tab = self.stage(Stage::Prs).active_tab();
        self.merge_landing.retain(|(landing, _, _)| *landing != key);
        self.merge_landing.push((key, tab, false));
    }
}
