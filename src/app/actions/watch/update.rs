use std::time::SystemTime;

use crate::app::actions::{UpdateTarget, WriteKind, timed_out};
use crate::app::{App, FOLLOW_UP, Request, Row, Stage};
use crate::config::UpdateMethod;
use crate::model::prs::{BranchUpdate, MergeState, PrState, PullRequest};
use crate::sources::failure::Failure;

use super::{Verdict, Watch, out_of_retries};

const UNCHECKED_RESULTS: u8 = 2;
const STALE_RESULTS: u8 = 2;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Follow {
    up_to_date: Option<u8>,
    updated: bool,
    awaits: Option<NewHead>,
    unchecked: u8,
    checks_due: Option<SystemTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewHead {
    Updated(u8),
    Maybe,
}

impl Follow {
    pub(super) fn holds(&self, pr: Option<&PullRequest>) -> bool {
        matches!(self.awaits, Some(NewHead::Updated(_)))
            || (self.unchecked > 0 && pr.is_some_and(|pr| pr.checks_detail.is_empty()))
    }
}

pub(super) fn behind(watch: &Watch, busy: bool, budget: u32, method: UpdateMethod) -> Verdict {
    if method == UpdateMethod::Rebase {
        Verdict::End("behind its base; update the branch".to_string(), true)
    } else if busy || watch.follow.up_to_date.is_some() {
        Verdict::Wait
    } else if watch.retries >= budget {
        Verdict::End(format!("behind its base; {}", out_of_retries(budget)), true)
    } else {
        Verdict::Update
    }
}

impl App {
    pub(super) fn follow_heads(&mut self, tab: usize) {
        let updating: Vec<u64> = self
            .writes
            .iter()
            .filter(|write| matches!(write.kind, WriteKind::Update(_)))
            .map(|write| write.subject)
            .collect();
        let Some(column) = self.prs.tab(tab) else {
            return;
        };
        let now = self.now;
        for watch in self.watches.iter_mut().filter(|watch| watch.tab == tab) {
            let key = watch.target.key();
            let Some(pr) = column
                .all()
                .iter()
                .find(|pr| pr.key() == key && pr.state == PrState::Open)
            else {
                continue;
            };
            let follow = &mut watch.follow;
            let settled = watch.quiet_until.is_none_or(|until| now >= until);
            if settled && pr.head_oid == watch.target.head_oid {
                follow.awaits = match follow.awaits {
                    Some(NewHead::Updated(left)) if left > 0 => Some(NewHead::Updated(left - 1)),
                    _ => None,
                };
                follow.up_to_date = follow.up_to_date.and_then(|left| left.checked_sub(1));
            }
            let moves = pr.head_oid != watch.target.head_oid
                && (follow.awaits.is_some() || updating.contains(&key));
            if moves {
                watch.target.head_oid.clone_from(&pr.head_oid);
                *follow = Follow {
                    unchecked: UNCHECKED_RESULTS,
                    checks_due: Some(now + FOLLOW_UP),
                    ..Follow::default()
                };
            }
            if settled && !matches!(pr.merge_state, MergeState::Behind | MergeState::Unknown) {
                follow.up_to_date = None;
            }
            if follow.unchecked > 0 && !pr.checks_detail.is_empty() {
                follow.unchecked = 0;
            } else if follow.unchecked > 0
                && !moves
                && follow.checks_due.is_none_or(|due| now >= due)
            {
                follow.unchecked -= 1;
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
        let shown = self.stage(Stage::Prs).active_tab();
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
        let pinned = watch.target.head_oid == target.head_oid;
        let awaits = match result {
            Ok(BranchUpdate::Updated) => Some(NewHead::Updated(STALE_RESULTS)),
            Err(_) if timed_out(result) => Some(NewHead::Maybe),
            _ => None,
        };
        if pinned && awaits.is_some() {
            watch.follow.awaits = awaits;
            watch.follow.updated = true;
        }
        if pinned && matches!(result, Ok(BranchUpdate::UpToDate)) {
            watch.follow.up_to_date = Some(STALE_RESULTS);
            if watch.follow.updated {
                watch.follow.awaits = Some(NewHead::Updated(STALE_RESULTS));
            }
        }
        if awaits.is_some() && watch.tab != shown {
            self.outbox
                .push(Request::RefreshOnce(Stage::Prs, watch.tab));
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
