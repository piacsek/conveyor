use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, FOLLOW_UP, Mode, Request, Row, Stage, pull_key};
use crate::model::health::{Event, EventKind};
use crate::model::prs::{
    Check, CheckConclusion, CheckState, MergeState, PrState, PullRequest, ReviewDecision,
    StatusChange,
};
use crate::sources::failure::FailureKind;

use super::{Choice, Failure, MergeTarget, Offer, StatusTarget, WriteKind, offer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchTarget {
    pub number: u64,
    pub repo: String,
    pub title: String,
    pub head_oid: String,
}

impl WatchTarget {
    pub fn key(&self) -> u64 {
        pull_key(&self.repo, self.number)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalTarget {
    pub repo: String,
    pub run_id: u64,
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
    wrote: bool,
    approvals: Vec<(u64, Option<bool>)>,
}

enum Verdict {
    Wait,
    Ask(Vec<u64>),
    Rerun(Vec<u64>),
    Merge {
        node_id: String,
        queue: bool,
        paid: bool,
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
                || (checks.is_empty() && pr.checks == CheckState::Pending)
                || checks.iter().any(|check| {
                    check.conclusion == CheckConclusion::Pending && !check.waits_for_approval
                })
                || checks.iter().any(|check| {
                    check.conclusion == CheckConclusion::Failure
                        && check.run_id.is_some()
                        && (!(check.run_finished || check.run_held_by.is_some())
                            || check.newer_run_working)
                }) =>
        {
            Verdict::Wait
        }
        PrState::Open if pr.checks == CheckState::Failure || has(CheckConclusion::Failure) => {
            let runs = pr.rerunnable_beside_approvals();
            if runs.is_empty() {
                held(watch, checks)
            } else if watch.retries >= budget {
                Verdict::End(out_of_retries(budget), true)
            } else {
                Verdict::Rerun(runs)
            }
        }
        PrState::Open => settle(watch, pr, budget),
    }
}

fn held(watch: &Watch, checks: &[Check]) -> Verdict {
    let held: Option<Vec<(u64, &str)>> = checks
        .iter()
        .filter(|check| check.conclusion == CheckConclusion::Failure)
        .map(|check| Some((check.run_id?, check.run_held_by.as_deref()?)))
        .collect();
    let Some(held) = held.filter(|held| !held.is_empty()) else {
        return Verdict::End("a failing check cannot be rerun".to_string(), true);
    };
    if let Some((_, job)) = held
        .iter()
        .find(|(run, _)| watch.approvals.contains(&(*run, Some(true))))
    {
        return Verdict::End(format!("{job} waits for an approval"), true);
    }
    let mut unasked: Vec<u64> = Vec::new();
    for (run, _) in held {
        if !watch.approvals.iter().any(|(asked, _)| *asked == run) && !unasked.contains(&run) {
            unasked.push(run);
        }
    }
    if unasked.is_empty() {
        Verdict::Wait
    } else {
        Verdict::Ask(unasked)
    }
}

fn mergeable(pr: &PullRequest) -> bool {
    matches!(
        pr.merge_state,
        MergeState::Clean | MergeState::HasHooks | MergeState::Unstable
    )
}

fn out_of_retries(budget: u32) -> String {
    if budget == 0 {
        "retries are off (prs.watch_retries = 0)".to_string()
    } else if budget == 1 {
        "no retries left after 1 try".to_string()
    } else {
        format!("no retries left after {budget} tries")
    }
}

fn settle(watch: &Watch, pr: &PullRequest, budget: u32) -> Verdict {
    let queue = pr.merge_queue_enabled;
    let news = pr
        .queue_event
        .as_ref()
        .filter(|event| queue && watch.seen.as_ref() != Some(*event))
        .map(|event| event.kind);
    let write = |paid: bool| {
        if paid && watch.retries >= budget {
            Verdict::End(out_of_retries(budget), true)
        } else {
            Verdict::Merge {
                node_id: pr.node_id.clone(),
                queue,
                paid,
            }
        }
    };
    match news {
        Some(EventKind::Removed) => Verdict::End("it left the merge queue".to_string(), false),
        Some(EventKind::Kicked) if mergeable(pr) => write(true),
        Some(_) => Verdict::Wait,
        None if !mergeable(pr) || (pr.auto_merge && !queue) => Verdict::Wait,
        None => write(watch.wrote),
    }
}

pub(in crate::app) fn watch_offer(pr: &PullRequest, watched: bool) -> Offer {
    let target = WatchTarget {
        number: pr.number,
        repo: pr.repo.clone(),
        title: pr.title.clone(),
        head_oid: pr.head_oid.clone(),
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
        if let Err(message) = self.reconfirm('w', target.key(), Choice::Watch(target.clone())) {
            self.notice = Some(message);
            return Action::Continue;
        }
        let tab = self.stage(Stage::Prs).active_tab();
        let number = target.number;
        let row = self
            .prs
            .tab(tab)
            .and_then(|column| column.all().iter().find(|pr| pr.key() == target.key()));
        let seen = row.and_then(|pr| pr.queue_event.clone());
        let enable = row
            .filter(|pr| pr.can_enable_auto_merge && !mergeable(pr) && pr.queue_position.is_none())
            .map(|pr| StatusTarget {
                number,
                repo: target.repo.clone(),
                title: target.title.clone(),
                head_oid: target.head_oid.clone(),
                change: StatusChange::EnableAutoMerge {
                    node_id: pr.node_id.clone(),
                    method: self.config.merge_method(&pr.repo),
                    head_oid: target.head_oid.clone(),
                },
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
            wrote: false,
            approvals: Vec::new(),
        });
        enable.map_or(Action::Refresh(Stage::Prs), Action::ChangeStatus)
    }

    pub(super) fn unwatch(&mut self, target: &WatchTarget) {
        let before = self.watches.len();
        self.watches
            .retain(|watch| watch.target.key() != target.key());
        if self.watches.len() < before {
            self.notice = Some(format!("stopped watching #{}", target.number));
        }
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
                    Mode::Confirm(pending) => pending.subject() == key,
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
                Verdict::Ask(run_ids) => self.ask_approvals(key, run_ids),
                Verdict::Rerun(run_ids) => self.watch_rerun(key, run_ids),
                Verdict::Merge {
                    node_id,
                    queue,
                    paid,
                } => self.watch_merge(key, node_id, queue, paid),
                Verdict::End(reason, marks) => self.end_watch(key, &reason, marks),
            }
        }
    }

    fn ask_approvals(&mut self, key: u64, run_ids: Vec<u64>) {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return;
        };
        for run_id in run_ids {
            watch.approvals.push((run_id, None));
            self.outbox.push(Request::Approval(ApprovalTarget {
                repo: watch.target.repo.clone(),
                run_id,
            }));
        }
    }

    pub(in crate::app) fn receive_approval(
        &mut self,
        target: &ApprovalTarget,
        result: &Result<bool, crate::sources::failure::Failure>,
    ) {
        let (repo, run_id) = (target.repo.as_str(), target.run_id);
        let reviewers = *result.as_ref().unwrap_or(&false);
        let mut tabs: Vec<usize> = Vec::new();
        for watch in &mut self.watches {
            if watch.target.repo != repo {
                continue;
            }
            for (asked, answer) in &mut watch.approvals {
                if *asked == run_id && answer.is_none() {
                    *answer = Some(reviewers);
                    tabs.push(watch.tab);
                }
            }
        }
        tabs.dedup();
        for tab in tabs {
            self.judge_watches(tab);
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

    fn watch_merge(&mut self, key: u64, node_id: String, queue: bool, paid: bool) {
        let Some(index) = self
            .watches
            .iter()
            .position(|watch| watch.target.key() == key)
        else {
            return;
        };
        if paid {
            self.watches[index].retries += 1;
        }
        self.watches[index].wrote = true;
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
        let harmless = result
            .as_ref()
            .err()
            .and_then(|failure| harmless(kind, failure));
        if let Some(notice) = harmless {
            self.clear_failure(Stage::Prs, key);
            self.notice = Some(format!("#{number} {notice}"));
            self.land(key);
        }
        match result {
            Ok(()) if matches!(kind, WriteKind::Merge(_)) => {
                self.watches.retain(|watch| watch.target.key() != key);
                self.notice = Some(format!("#{number} merged by its watch"));
            }
            Err(failure) if failure.kind() != FailureKind::TimedOut && harmless.is_none() => {
                self.end_watch(key, &refused(kind), false);
            }
            _ if tab != self.stage(Stage::Prs).active_tab() => {
                self.merge_landing.push((key, tab, false));
            }
            _ => {}
        }
    }
}

fn harmless(kind: &WriteKind, failure: &crate::sources::failure::Failure) -> Option<&'static str> {
    let text = failure.to_string().to_ascii_lowercase();
    match kind {
        WriteKind::Status(_, StatusChange::EnableAutoMerge { .. })
            if text.contains("is in clean status") =>
        {
            Some("can merge now; its watch merges it")
        }
        WriteKind::Status(_, StatusChange::Enqueue { .. })
            if text.contains("already") && text.contains("queue") =>
        {
            Some("is in the merge queue already")
        }
        _ => None,
    }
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
