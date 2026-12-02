use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, FOLLOW_UP, Mode, Request, Row, Stage, pull_key};
use crate::config::MergeMethod;
use crate::model::health::{Event, EventKind};
use crate::model::prs::{
    CheckConclusion, CheckState, MergeState, PrState, PullRequest, ReviewDecision, StatusChange,
};
use crate::sources::failure::FailureKind;

use super::{Choice, Failure, MergeTarget, Offer, StatusTarget, WriteKind, offer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchTarget {
    pub number: u64,
    pub repo: String,
    pub title: String,
    pub head_oid: String,
    pub auto_merge: Option<StatusChange>,
}

impl WatchTarget {
    pub fn key(&self) -> u64 {
        pull_key(&self.repo, self.number)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub target: WatchTarget,
    pub tab: usize,
    retries: u32,
    sent: Option<WriteKind>,
    quiet_until: Option<SystemTime>,
    ask_at: SystemTime,
    seen: Option<Event>,
}

enum Verdict {
    Wait,
    Rerun(Vec<u64>),
    Merge {
        node_id: String,
        queue: bool,
        requeue: bool,
    },
    End(String, bool),
}

fn verdict(watch: &Watch, pr: Option<&PullRequest>, busy: bool, budget: u32) -> Verdict {
    let Some(pr) = pr else {
        return Verdict::End("it left My PRs".to_string(), false);
    };
    let checks = &pr.checks_detail;
    let has = |conclusion| checks.iter().any(|check| check.conclusion == conclusion);
    match pr.state {
        PrState::Merged => Verdict::End("it was merged".to_string(), false),
        PrState::Closed => Verdict::End("it was closed".to_string(), false),
        PrState::Open if pr.head_oid != watch.target.head_oid => {
            Verdict::End("new commits were pushed".to_string(), false)
        }
        PrState::Open if pr.is_draft => Verdict::End("it is a draft".to_string(), false),
        PrState::Open if pr.queue_position.is_some() => Verdict::Wait,
        PrState::Open if pr.merge_state == MergeState::Dirty => {
            Verdict::End("has conflicts with its base".to_string(), true)
        }
        PrState::Open if pr.review == ReviewDecision::ChangesRequested => {
            Verdict::End("changes were requested".to_string(), true)
        }
        PrState::Open
            if busy
                || pr.checks == CheckState::Pending
                || has(CheckConclusion::Pending)
                || checks.iter().any(|check| {
                    check.conclusion == CheckConclusion::Failure
                        && check.run_id.is_some()
                        && (!check.run_finished || check.newer_run_running)
                }) =>
        {
            Verdict::Wait
        }
        PrState::Open if pr.checks == CheckState::Failure || has(CheckConclusion::Failure) => {
            let runs = pr.rerunnable_runs();
            if runs.is_empty() {
                Verdict::End("a failing check cannot be rerun".to_string(), true)
            } else if budget == 0 {
                Verdict::End("reruns are off (prs.watch_retries = 0)".to_string(), true)
            } else if watch.retries >= budget {
                Verdict::End(format!("still failing after {budget} reruns"), true)
            } else {
                Verdict::Rerun(runs)
            }
        }
        PrState::Open => settle(watch, pr, budget),
    }
}

fn mergeable(pr: &PullRequest) -> bool {
    matches!(
        pr.merge_state,
        MergeState::Clean | MergeState::HasHooks | MergeState::Unstable
    )
}

fn settle(watch: &Watch, pr: &PullRequest, budget: u32) -> Verdict {
    let mergeable = mergeable(pr);
    let merge = |requeue| Verdict::Merge {
        node_id: pr.node_id.clone(),
        queue: pr.merge_queue_enabled || requeue,
        requeue,
    };
    let Some(event) = &pr.queue_event else {
        return if pr.auto_merge || !mergeable {
            Verdict::Wait
        } else {
            merge(false)
        };
    };
    let at_start = watch.seen.as_ref() == Some(event);
    match event.kind {
        EventKind::Removed if !at_start => {
            Verdict::End("it left the merge queue".to_string(), false)
        }
        EventKind::Kicked | EventKind::Removed if watch.retries >= budget => {
            let reason = match event.kind {
                EventKind::Kicked => "kicked from the merge queue, no retries left",
                _ => "it left the merge queue, no retries left",
            };
            Verdict::End(reason.to_string(), true)
        }
        EventKind::Kicked | EventKind::Removed if mergeable => merge(true),
        _ => Verdict::Wait,
    }
}

pub(in crate::app) fn watch_offer(pr: &PullRequest, watched: bool, method: MergeMethod) -> Offer {
    let target = WatchTarget {
        number: pr.number,
        repo: pr.repo.clone(),
        title: pr.title.clone(),
        head_oid: pr.head_oid.clone(),
        auto_merge: (pr.can_enable_auto_merge && !mergeable(pr)).then(|| {
            StatusChange::EnableAutoMerge {
                node_id: pr.node_id.clone(),
                method,
                head_oid: pr.head_oid.clone(),
            }
        }),
    };
    if watched {
        return offer('w', "unwatch", Ok(Choice::Unwatch(target)));
    }
    let number = pr.number;
    let refusal = match pr.state {
        PrState::Merged => Some(format!("#{number} is merged")),
        PrState::Closed => Some(format!("#{number} is closed")),
        PrState::Open if pr.is_draft => Some(format!("#{number} is a draft")),
        PrState::Open if pr.merge_state == MergeState::Dirty => {
            Some(format!("#{number} has conflicts with its base"))
        }
        PrState::Open if pr.review == ReviewDecision::ChangesRequested => {
            Some(format!("changes were requested on #{number}"))
        }
        PrState::Open => None,
    };
    offer('w', "watch", refusal.map_or(Ok(Choice::Watch(target)), Err))
}

impl App {
    pub fn watching(&self, key: u64) -> bool {
        self.watches.iter().any(|watch| watch.target.key() == key)
    }

    pub(super) fn confirm_watch(&mut self, key: KeyEvent, target: WatchTarget) -> Action {
        if key.code != KeyCode::Char('y') || !key.modifiers.is_empty() {
            self.notice = Some("nothing changed".to_string());
            return Action::Continue;
        }
        if let Err(message) = self.reconfirm(
            'w',
            &target.repo,
            target.number,
            Choice::Watch(target.clone()),
        ) {
            self.notice = Some(message);
            return Action::Continue;
        }
        let tab = self.stage(Stage::Prs).active_tab();
        let number = target.number;
        let seen = self
            .prs
            .tab(tab)
            .and_then(|column| column.all().iter().find(|pr| pr.key() == target.key()))
            .and_then(|pr| pr.queue_event.clone());
        let enable = target.auto_merge.clone().map(|change| StatusTarget {
            number,
            repo: target.repo.clone(),
            title: target.title.clone(),
            head_oid: target.head_oid.clone(),
            change,
        });
        let sent = enable.as_ref().map(|status| {
            let kind = WriteKind::Status(number, status.change.clone());
            self.start_write_in(Stage::Prs, tab, status.key(), kind.clone());
            kind
        });
        self.notice = Some(format!("watching #{number}"));
        self.watches.push(Watch {
            target,
            tab,
            retries: 0,
            sent,
            quiet_until: None,
            ask_at: self.now + self.refresh_interval(),
            seen,
        });
        enable.map_or(Action::Refresh(Stage::Prs), Action::ChangeStatus)
    }

    pub(super) fn unwatch(&mut self, target: &WatchTarget) {
        self.watches
            .retain(|watch| watch.target.key() != target.key());
        self.notice = Some(format!("stopped watching #{}", target.number));
    }

    pub(in crate::app) fn ask_for_hidden_watches(&mut self) {
        let shown = self.stage(Stage::Prs).active_tab();
        let next = self.now + self.refresh_interval();
        let background = self.config.prs.background_tabs;
        for watch in &mut self.watches {
            if background || watch.tab == shown {
                watch.ask_at = next;
            } else if self.now >= watch.ask_at {
                watch.ask_at = next;
                self.outbox
                    .push(Request::RefreshOnce(Stage::Prs, watch.tab));
            }
        }
    }

    fn refresh_interval(&self) -> Duration {
        Duration::from_secs(self.config.prs.refresh_secs)
    }

    pub(in crate::app) fn judge_watches(&mut self, tab: usize) {
        let budget = self.config.prs.watch_retries;
        let verdicts: Vec<(u64, Verdict)> = self
            .watches
            .iter()
            .filter(|watch| watch.tab == tab)
            .map(|watch| {
                let key = watch.target.key();
                let pr = self
                    .prs
                    .tab(tab)
                    .and_then(|column| column.all().iter().find(|pr| pr.key() == key));
                let quiet = watch.quiet_until.is_some_and(|until| self.now < until);
                let asking = match &self.mode {
                    Mode::Manage(menu) => menu.subject == key,
                    Mode::Confirm(pending) => {
                        let (repo, number) = pending.pull();
                        pull_key(repo, number) == key
                    }
                    _ => false,
                };
                let busy = quiet
                    || asking
                    || self
                        .merge_landing
                        .iter()
                        .any(|(landing, _, _)| *landing == key)
                    || watch.sent.is_some()
                    || self.write_on(Stage::Prs, key).is_some();
                (key, verdict(watch, pr, busy, budget))
            })
            .collect();
        for (key, verdict) in verdicts {
            match verdict {
                Verdict::Wait => {}
                Verdict::Rerun(run_ids) => self.watch_rerun(key, run_ids),
                Verdict::Merge {
                    node_id,
                    queue,
                    requeue,
                } => self.watch_merge(key, node_id, queue, requeue),
                Verdict::End(reason, marks) => self.end_watch(key, &reason, marks),
            }
        }
    }

    fn watch_rerun(&mut self, key: u64, run_ids: Vec<u64>) {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return;
        };
        let (number, repo, tab) = (watch.target.number, watch.target.repo.clone(), watch.tab);
        let label = match run_ids.len() {
            1 => format!("#{number}"),
            runs => format!("#{number} ({runs} runs)"),
        };
        let kind = WriteKind::Rerun {
            run_ids: run_ids.clone(),
            label,
            tab,
        };
        watch.retries += 1;
        watch.sent = Some(kind.clone());
        self.start_write_in(Stage::Prs, tab, key, kind);
        self.outbox.push(Request::Rerun { repo, run_ids });
    }

    fn watch_merge(&mut self, key: u64, node_id: String, queue: bool, requeue: bool) {
        let Some(index) = self
            .watches
            .iter()
            .position(|watch| watch.target.key() == key)
        else {
            return;
        };
        if requeue {
            self.watches[index].retries += 1;
        }
        let target = self.watches[index].target.clone();
        let tab = self.watches[index].tab;
        let (kind, request) = if queue {
            let change = StatusChange::Enqueue {
                node_id,
                head_oid: target.head_oid.clone(),
                jump: false,
            };
            (
                WriteKind::Status(target.number, change.clone()),
                Request::ChangeStatus(StatusTarget {
                    number: target.number,
                    repo: target.repo,
                    title: target.title,
                    head_oid: target.head_oid,
                    change,
                }),
            )
        } else {
            let method = self.config.merge_method(&target.repo);
            (
                WriteKind::Merge(target.number),
                Request::Merge(MergeTarget {
                    number: target.number,
                    repo: target.repo,
                    title: target.title,
                    head_oid: target.head_oid,
                    method,
                }),
            )
        };
        self.watches[index].sent = Some(kind.clone());
        self.start_write_in(Stage::Prs, tab, key, kind);
        self.outbox.push(request);
    }

    fn end_watch(&mut self, key: u64, reason: &str, marks: bool) {
        let Some(index) = self
            .watches
            .iter()
            .position(|watch| watch.target.key() == key)
        else {
            return;
        };
        let watch = self.watches.remove(index);
        self.notice = Some(format!(
            "stopped watching #{}: {reason}",
            watch.target.number
        ));
        if marks {
            self.clear_failure(Stage::Prs, key);
            self.failures.push(Failure {
                stage: Stage::Prs,
                subject: key,
                action: "watch".to_string(),
                kind: FailureKind::Other,
                message: reason.to_string(),
                unanswered: None,
                at: self.now,
            });
        }
    }

    pub(in crate::app) fn watched_rerun_landed(
        &mut self,
        stage: Stage,
        subject: u64,
        failed: bool,
    ) {
        if stage != Stage::Prs {
            return;
        }
        let quiet = self.now + FOLLOW_UP;
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == subject)
        else {
            return;
        };
        watch.quiet_until = Some(quiet);
        let ours = matches!(watch.sent, Some(WriteKind::Rerun { .. }));
        if ours {
            watch.sent = None;
        }
        if ours && failed {
            self.end_watch(subject, "its rerun failed", false);
        }
    }

    pub(in crate::app) fn watched_write_landed(
        &mut self,
        key: u64,
        kind: &WriteKind,
        result: &Result<(), crate::sources::failure::Failure>,
    ) {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key && watch.sent.as_ref() == Some(kind))
        else {
            return;
        };
        watch.sent = None;
        let (number, tab) = (watch.target.number, watch.tab);
        match result {
            Ok(()) if matches!(kind, WriteKind::Merge(_)) => {
                self.watches.retain(|watch| watch.target.key() != key);
                self.notice = Some(format!("#{number} merged by its watch"));
            }
            Err(failure)
                if failure.kind() != FailureKind::TimedOut && !clean_status(kind, failure) =>
            {
                self.end_watch(key, &refused(kind), false);
            }
            _ if tab != self.stage(Stage::Prs).active_tab() => {
                self.merge_landing.push((key, tab, false));
            }
            _ => {}
        }
    }
}

fn clean_status(kind: &WriteKind, failure: &crate::sources::failure::Failure) -> bool {
    matches!(
        kind,
        WriteKind::Status(_, StatusChange::EnableAutoMerge { .. })
    ) && failure
        .to_string()
        .to_ascii_lowercase()
        .contains("is in clean status")
}

fn refused(kind: &WriteKind) -> String {
    match kind {
        WriteKind::Merge(_) => "its merge failed",
        WriteKind::Status(_, StatusChange::Enqueue { .. }) => {
            "it could not be added to the merge queue"
        }
        _ => "auto-merge could not be enabled",
    }
    .to_string()
}
