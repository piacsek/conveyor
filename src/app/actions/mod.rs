use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::config::UpdateMethod;
use crate::model::prs::StatusChange;

use super::{Action, App, Mode, Stage};

mod batch;
mod checkout;
mod copy;
mod failures;
mod handoff;
mod memory;
mod merge;
mod refusal;
mod rerun;
mod status;
mod sync;
mod update;
mod watch;
mod writes;

pub(super) use batch::Batch;
use batch::Outcome;
pub use batch::{BatchLine, BatchMenu};
pub use checkout::CheckoutTarget;
pub use copy::Missing;
pub(super) use copy::copy_offer;
pub use failures::Failure;
use failures::{may_have_happened, timed_out};
pub(super) use handoff::login_offer;
pub use handoff::{Handoff, K9sTarget, TshTarget};
pub use memory::MemoryTarget;
pub(super) use memory::{memory_offer, memory_target};
pub use merge::MergeTarget;
pub use rerun::Rerun;
pub(super) use rerun::rerun_offer;
pub use status::StatusTarget;
pub use sync::SyncTarget;
pub(super) use sync::sync_offer;
pub use update::UpdateTarget;
pub(super) use update::conflicts;
pub(super) use watch::watch_offer;
pub use watch::{Watch, WatchTarget};
pub use writes::{Write, WriteKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Merge(MergeTarget),
    Update(UpdateTarget),
    Rerun(Rerun),
    Status(StatusTarget),
    Checkout(CheckoutTarget),
    HandOver(Handoff),
    Sync(SyncTarget),
    Copy(Missing),
    Watch(WatchTarget),
    Unwatch(WatchTarget),
    Memory(MemoryTarget),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub key: char,
    pub label: String,
    pub choice: Result<Choice, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub subject: u64,
    pub title: String,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Merge(MergeTarget),
    UpdateBranch(UpdateTarget),
    Status(StatusTarget),
    Watch(WatchTarget),
    Sync(SyncTarget),
}

impl Pending {
    pub fn pull(&self) -> Option<(&str, u64)> {
        match self {
            Pending::Merge(target) => Some((&target.repo, target.number)),
            Pending::UpdateBranch(target) => Some((&target.repo, target.number)),
            Pending::Status(target) => Some((&target.repo, target.number)),
            Pending::Watch(target) => Some((&target.repo, target.number)),
            Pending::Sync(_) => None,
        }
    }

    pub fn subject(&self) -> u64 {
        match self {
            Pending::Merge(target) => target.key(),
            Pending::UpdateBranch(target) => target.key(),
            Pending::Status(target) => target.key(),
            Pending::Watch(target) => target.key(),
            Pending::Sync(target) => target.key(),
        }
    }
}

impl App {
    pub(super) fn confirm(&mut self, key: KeyEvent) -> Action {
        let Mode::Confirm(pending) = std::mem::take(&mut self.mode) else {
            return Action::Continue;
        };
        if let Some(busy) = self.busy_with(pending.subject()) {
            self.notice = Some(busy);
            return Action::Continue;
        }
        match pending {
            Pending::Merge(target) => self.confirm_merge(key, target),
            Pending::UpdateBranch(target) => self.confirm_update(key, target),
            Pending::Status(target) => self.confirm_status(key, target),
            Pending::Watch(target) => self.confirm_watch(key, target),
            Pending::Sync(target) => self.confirm_sync(key, target),
        }
    }

    pub(super) fn ask_to_manage(&mut self) {
        if self.ask_batch() {
            return;
        }
        if let Some(busy) = self.write_in_flight() {
            match self.menu() {
                Ok(mut menu) => {
                    let watched = self.focus == Stage::Prs && self.watching(menu.subject);
                    menu.offers.retain(|offer| {
                        (watched && offer.key == 'w')
                            || matches!(offer.choice, Ok(Choice::Memory(_)))
                    });
                    if menu.offers.is_empty() {
                        self.notice = Some(busy);
                    } else {
                        self.mode = Mode::Manage(menu);
                    }
                }
                Err(_) => self.notice = Some(busy),
            }
            return;
        }
        match self.menu() {
            Ok(menu) => self.mode = Mode::Manage(menu),
            Err(message) => self.notice = Some(message),
        }
    }

    fn write_in_flight(&self) -> Option<String> {
        self.busy_with(self.selected_key()?)
    }

    fn busy_with(&self, key: u64) -> Option<String> {
        self.writes
            .iter()
            .find(|write| write.subject == key && self.focus.pull_group().contains(&write.stage))
            .map(Write::progress)
    }

    fn menu(&self) -> Result<Menu, String> {
        self.stage(self.focus).menu(&self.context())
    }

    pub(super) fn manage(&mut self, key: KeyEvent) -> Action {
        let Mode::Manage(menu) = std::mem::take(&mut self.mode) else {
            return Action::Continue;
        };
        let picked = match key.code {
            KeyCode::Char(letter) if key.modifiers.is_empty() => menu
                .offers
                .iter()
                .find(|offer| offer.key == letter)
                .cloned(),
            _ => None,
        };
        let Some(picked) = picked else {
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        };
        let Ok(choice) = picked.choice.clone() else {
            self.mode = Mode::Manage(menu);
            return Action::Continue;
        };
        if let Choice::Unwatch(target) = &choice {
            self.unwatch(target);
            return Action::Continue;
        }
        if let Some(busy) = self.busy_with(menu.subject)
            && !matches!(choice, Choice::Memory(_))
        {
            self.notice = Some(busy);
            return Action::Continue;
        }
        match self.menu() {
            Err(message) => {
                self.notice = Some(message);
                return Action::Continue;
            }
            Ok(fresh) if fresh.subject != menu.subject => {
                self.notice = Some(self.stage(self.focus).changed());
                return Action::Continue;
            }
            Ok(fresh) => match fresh
                .offers
                .into_iter()
                .find(|offer| offer.key == picked.key)
            {
                Some(offer) if offer == picked => {}
                Some(Offer {
                    choice: Err(reason),
                    ..
                }) => {
                    self.notice = Some(reason);
                    return Action::Continue;
                }
                _ => {
                    self.notice = Some(self.stage(self.focus).changed());
                    return Action::Continue;
                }
            },
        }
        match choice {
            Choice::Merge(target) => self.mode = Mode::Confirm(Pending::Merge(target)),
            Choice::Update(target) if target.method == UpdateMethod::Rebase => {
                self.mode = Mode::Confirm(Pending::UpdateBranch(target));
            }
            Choice::Update(target) => return self.send_update(target),
            Choice::Rerun(rerun) => return self.send_rerun(rerun),
            Choice::Status(target)
                if self.focus == Stage::Queue
                    || matches!(
                        target.change,
                        StatusChange::Close | StatusChange::Approve { .. }
                    )
                    || target.change.lands_a_merge() =>
            {
                self.mode = Mode::Confirm(Pending::Status(target));
            }
            Choice::Status(target) => return self.send_status(target),
            Choice::Checkout(target) => return self.send_checkout(target),
            Choice::HandOver(handoff) => return Action::HandOver(handoff),
            Choice::Copy(missing) => {
                self.notice = Some(missing.notice());
                return Action::Copy(missing.markdown(self.now));
            }
            Choice::Sync(target) => self.mode = Mode::Confirm(Pending::Sync(target)),
            Choice::Watch(target) => self.mode = Mode::Confirm(Pending::Watch(target)),
            Choice::Memory(target) => return self.open_memory(target),
            Choice::Unwatch(_) => {}
        }
        Action::Continue
    }

    fn reconfirm(&self, key: char, subject: u64, expected: Choice) -> Result<(), String> {
        let menu = self.menu()?;
        let changed = || self.stage(self.focus).changed();
        if menu.subject != subject {
            return Err(changed());
        }
        match menu.offers.into_iter().find(|offer| offer.key == key) {
            Some(Offer {
                choice: Ok(choice), ..
            }) if choice == expected => Ok(()),
            Some(Offer {
                choice: Err(reason),
                ..
            }) => Err(reason),
            _ => Err(changed()),
        }
    }
}

pub(super) fn offer(key: char, label: &str, choice: Result<Choice, String>) -> Offer {
    Offer {
        key,
        label: label.to_string(),
        choice,
    }
}
