use crate::app::actions::{UpdateTarget, WriteKind, timed_out};
use crate::app::{App, FOLLOW_UP, Request, Row, Stage};
use crate::config::UpdateMethod;
use crate::model::prs::{BranchUpdate, MergeState, PrState};
use crate::sources::failure::FailureKind;

impl App {
    pub(super) fn repin_watches(&mut self, tab: usize) {
        let Some(column) = self.prs.tab(tab) else {
            return;
        };
        let updating: Vec<u64> = self
            .watches
            .iter()
            .map(|watch| watch.target.key())
            .filter(|key| {
                self.write_on(Stage::Prs, *key)
                    .is_some_and(|write| matches!(write.kind, WriteKind::Update(_)))
            })
            .collect();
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
            let in_flight = updating.contains(&key);
            let settled = watch.quiet_until.is_none_or(|until| now >= until);
            if watch.adopt && settled && pr.head_oid == watch.target.head_oid {
                watch.adopt = false;
            }
            let moves =
                pr.head_oid != watch.target.head_oid && (watch.repin || watch.adopt || in_flight);
            if moves {
                watch.target.head_oid.clone_from(&pr.head_oid);
                watch.repin = false;
                watch.adopt = false;
                watch.moved = in_flight;
                watch.up_to_date = false;
                watch.refunded = false;
                watch.unchecked = 2;
                watch.checks_due = Some(now + FOLLOW_UP);
            }
            if pr.merge_state != MergeState::Behind {
                watch.up_to_date = false;
            }
            if watch.unchecked > 0 && pr.head_oid == watch.target.head_oid {
                if !pr.checks_detail.is_empty() {
                    watch.unchecked = 0;
                } else if !moves && watch.checks_due.is_none_or(|due| now >= due) {
                    watch.unchecked -= 1;
                }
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
        watch.adopt = false;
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
        key: u64,
        number: u64,
        result: &Result<BranchUpdate, crate::sources::failure::Failure>,
    ) {
        let Some(watch) = self.watches.iter_mut().find(|watch| {
            watch.target.key() == key
                && (watch.sent.is_none() || watch.sent == Some(WriteKind::Update(number)))
        }) else {
            return;
        };
        let ours = watch.sent.take().is_some();
        let updated = matches!(result, Ok(BranchUpdate::Updated));
        watch.repin |= updated && !watch.moved;
        watch.moved = false;
        watch.adopt |= timed_out(result);
        if !ours {
            return;
        }
        if matches!(result, Ok(BranchUpdate::UpToDate)) {
            if !watch.refunded {
                watch.retries = watch.retries.saturating_sub(1);
            }
            watch.refunded = true;
            watch.up_to_date = true;
        }
        watch.quiet_until = Some(self.now + FOLLOW_UP);
        let tab = watch.tab;
        if (updated || timed_out(result)) && tab != self.stage(Stage::Prs).active_tab() {
            self.outbox.push(Request::RefreshOnce(Stage::Prs, tab));
        }
        match result {
            Ok(BranchUpdate::Conflicts) => {
                self.end_watch(key, "has conflicts with its base", false);
            }
            Err(failure) if failure.kind() != FailureKind::TimedOut => {
                self.end_watch(key, "its update failed", false);
            }
            _ => {}
        }
    }
}
