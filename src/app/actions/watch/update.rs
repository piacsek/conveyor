use crate::app::actions::{UpdateTarget, WriteKind, timed_out};
use crate::app::{App, FOLLOW_UP, Request, Row, Stage};
use crate::config::UpdateMethod;
use crate::model::prs::{BranchUpdate, MergeState};
use crate::sources::failure::Failure;

use super::{Verdict, Watch, out_of_retries};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Follow {
    up_to_date: bool,
}

pub(super) fn behind(watch: &Watch, busy: bool, budget: u32, method: UpdateMethod) -> Verdict {
    if method == UpdateMethod::Rebase {
        Verdict::End("behind its base; update the branch".to_string(), true)
    } else if busy || watch.follow.up_to_date {
        Verdict::Wait
    } else if watch.retries >= budget {
        Verdict::End(format!("behind its base; {}", out_of_retries(budget)), true)
    } else {
        Verdict::Update
    }
}

impl App {
    pub(super) fn follow_heads(&mut self, tab: usize) {
        let Some(column) = self.prs.tab(tab) else {
            return;
        };
        for watch in self.watches.iter_mut().filter(|watch| watch.tab == tab) {
            let key = watch.target.key();
            let Some(pr) = column.all().iter().find(|pr| pr.key() == key) else {
                continue;
            };
            if pr.merge_state != MergeState::Behind {
                watch.follow.up_to_date = false;
            }
        }
    }

    pub(super) fn watch_update(&mut self, key: u64) {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return;
        };
        let target = watch.target.clone();
        let tab = watch.tab;
        let kind = WriteKind::Update(target.number);
        watch.retries += 1;
        watch.sent = Some(kind.clone());
        self.start_write_in(Stage::Prs, tab, key, kind);
        self.outbox.push(Request::UpdateBranch(UpdateTarget {
            number: target.number,
            repo: target.repo,
            title: target.title,
            head_oid: target.head_oid,
            method: UpdateMethod::Merge,
        }));
    }

    pub(in crate::app) fn watched_update_landed(
        &mut self,
        target: &UpdateTarget,
        result: &Result<BranchUpdate, Failure>,
    ) {
        let key = target.key();
        let quiet = self.now + FOLLOW_UP;
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return;
        };
        let ours = watch.sent == Some(WriteKind::Update(target.number));
        if ours {
            watch.sent = None;
        }
        watch.quiet_until = Some(quiet);
        if matches!(result, Ok(BranchUpdate::UpToDate)) {
            watch.follow.up_to_date = true;
        }
        if !ours {
            return;
        }
        match result {
            Ok(BranchUpdate::Conflicts) => {
                self.end_watch(key, "has conflicts with its base", false);
            }
            Err(_) if !timed_out(result) => self.end_watch(key, "its update failed", false),
            _ => {}
        }
    }
}
