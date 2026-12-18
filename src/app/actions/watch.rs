use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::{Action, App, Mode, Request, Row, Stage, pull_key};
use crate::config::UpdateMethod;
use crate::model::health::{Event, EventKind};
use crate::model::prs::{
    CheckConclusion, CheckState, MergeState, PrState, PullRequest, ReviewDecision, StatusChange,
};
use crate::sources::failure::FailureKind;

use super::{Choice, Failure, MergeTarget, Offer, StatusTarget, WriteKind, offer};

mod landed;
mod update;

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
pub struct Watch {
    pub target: WatchTarget,
    pub tab: usize,
    retries: u32,
    sent: Option<WriteKind>,
    quiet_until: Option<SystemTime>,
    ask_at: SystemTime,
    seen: Option<Event>,
    answering: Option<Event>,
    landed: u8,
    wrote: bool,
    behind: bool,
    left: bool,
    kept: bool,
    missed: bool,
    merged: bool,
    failed_reads: u8,
    failed_walks: u8,
    held_since: Option<SystemTime>,
    follow: update::Follow,
}

const STALE_REFRESHES: u8 = 2;
const HELD_FOR: Duration = Duration::from_secs(30 * 60);

enum Verdict {
    Wait,
    Rerun(Vec<u64>),
    Merge {
        node_id: String,
        queue: bool,
        paid: bool,
        behind: bool,
    },
    End(String, bool),
    Update,
    Held,
    Landing,
    Merged,
    Left,
    Kept,
}

fn verdict(
    watch: &Watch,
    pr: Option<&PullRequest>,
    busy: bool,
    budget: u32,
    method: UpdateMethod,
) -> Verdict {
    let Some(pr) = pr else {
        return Verdict::Left;
    };
    let checks = &pr.checks_detail;
    let has = |conclusion| checks.iter().any(|check| check.conclusion == conclusion);
    let running = checks
        .iter()
        .any(|check| check.conclusion == CheckConclusion::Pending && !check.awaiting_approval);
    match pr.state {
        PrState::Merged => Verdict::Merged,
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
        PrState::Open if behind_on_a_plain_base(pr) => update::behind(watch, busy, budget, method),
        PrState::Open
            if busy
                || pr.checks == CheckState::Pending
                || running
                || checks.iter().any(|check| {
                    check.conclusion == CheckConclusion::Failure
                        && check.run_id.is_some()
                        && ((!check.run_finished && !check.run_awaits_approval)
                            || check.newer_run_running)
                }) =>
        {
            Verdict::Wait
        }
        PrState::Open if pr.checks == CheckState::Failure || has(CheckConclusion::Failure) => {
            let runs = pr.rerunnable_runs();
            let held = checks.iter().any(|check| {
                check.conclusion == CheckConclusion::Failure && check.run_awaits_approval
            });
            if runs.is_empty() && held {
                Verdict::Held
            } else if runs.is_empty() {
                Verdict::End("a failing check cannot be rerun".to_string(), true)
            } else if watch.retries >= budget {
                Verdict::End(out_of_retries(budget), true)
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

fn queueable_behind(pr: &PullRequest) -> bool {
    pr.merge_state == MergeState::Behind
        && pr.merge_queue_enabled
        && matches!(pr.review, ReviewDecision::Approved | ReviewDecision::None)
}

fn behind_on_a_plain_base(pr: &PullRequest) -> bool {
    pr.merge_state == MergeState::Behind
        && !pr.merge_queue_enabled
        && matches!(pr.review, ReviewDecision::Approved | ReviewDecision::None)
}

pub(super) fn out_of_retries(budget: u32) -> String {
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
    let ready = mergeable(pr) || queueable_behind(pr);
    let write = |paid: bool| {
        if paid && watch.retries >= budget {
            Verdict::End(out_of_retries(budget), true)
        } else {
            Verdict::Merge {
                node_id: pr.node_id.clone(),
                queue,
                paid,
                behind: queueable_behind(pr),
            }
        }
    };
    match news {
        Some(EventKind::Removed) => Verdict::End("it left the merge queue".to_string(), false),
        Some(EventKind::Kicked) if ready => write(true),
        Some(_) => Verdict::Wait,
        None if !ready || (pr.auto_merge && !queue) => Verdict::Wait,
        None if watch.landed > 0 => Verdict::Landing,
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
        self.notice = Some(format!("watching #{number}"));
        self.watches.push(Watch {
            target,
            tab,
            retries: 0,
            sent: None,
            quiet_until: None,
            ask_at: self.now + self.refresh_interval(),
            seen,
            answering: None,
            landed: 0,
            wrote: false,
            behind: false,
            left: false,
            kept: false,
            missed: false,
            merged: false,
            failed_reads: 0,
            failed_walks: 0,
            held_since: None,
            follow: update::Follow::default(),
        });
        Action::Refresh(Stage::Prs)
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
        let method = self.config.prs.update_method;
        self.follow_heads(tab);
        let verdicts: Vec<(u64, Verdict)> = self
            .watches
            .iter()
            .filter(|watch| watch.tab == tab)
            .map(|watch| {
                let key = watch.target.key();
                if self.prs.kept_in(tab, key) {
                    return (key, Verdict::Kept);
                }
                let pr = self.prs.read_in(tab, key);
                let quiet = watch.quiet_until.is_some_and(|until| self.now < until);
                let asking = match &self.mode {
                    Mode::Manage(menu) => menu.subject == key,
                    Mode::Confirm(pending) => pending.subject() == key,
                    Mode::Batch(menu) => menu.keys.contains(&key),
                    _ => false,
                };
                let busy = quiet
                    || asking
                    || self
                        .merge_landing
                        .iter()
                        .any(|(landing, _, _)| *landing == key)
                    || watch.sent.is_some()
                    || watch.follow.holds(pr, self.now)
                    || self.write_on(Stage::Prs, key).is_some();
                (key, verdict(watch, pr, busy, budget, method))
            })
            .collect();
        for (key, verdict) in verdicts {
            if !matches!(verdict, Verdict::Held) {
                self.watches
                    .iter_mut()
                    .filter(|watch| watch.target.key() == key)
                    .for_each(|watch| watch.held_since = None);
            }
            self.watches
                .iter_mut()
                .filter(|watch| watch.target.key() == key)
                .for_each(|watch| watch.kept = matches!(verdict, Verdict::Kept));
            if !matches!(verdict, Verdict::Left | Verdict::Kept) {
                self.watches
                    .iter_mut()
                    .filter(|watch| watch.target.key() == key)
                    .for_each(|watch| {
                        watch.left = false;
                        watch.missed = false;
                        watch.failed_reads = 0;
                        watch.failed_walks = 0;
                    });
            }
            match verdict {
                Verdict::Wait => {}
                Verdict::Held => self.watch_held(key),
                Verdict::Landing => self
                    .watches
                    .iter_mut()
                    .filter(|watch| watch.target.key() == key)
                    .for_each(|watch| watch.landed -= 1),
                Verdict::Rerun(run_ids) => self.watch_rerun(key, run_ids),
                Verdict::Merge {
                    node_id,
                    queue,
                    paid,
                    behind,
                } => self.watch_merge(key, node_id, queue, paid, behind),
                Verdict::End(reason, marks) => self.end_watch(key, &reason, marks),
                Verdict::Update => self.watch_update(key),
                Verdict::Merged => self.watch_merged(key),
                Verdict::Left => self.watch_left(key, tab),
                Verdict::Kept => self.read_watched_state(key),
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

    fn watch_merge(&mut self, key: u64, node_id: String, queue: bool, paid: bool, behind: bool) {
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
        let target = self.watches[index].target.clone();
        let tab = self.watches[index].tab;
        let answering = self
            .prs
            .tab(tab)
            .and_then(|column| column.all().iter().find(|pr| pr.key() == key))
            .and_then(|pr| pr.queue_event.clone());
        let watch = &mut self.watches[index];
        watch.wrote = true;
        watch.behind = behind;
        watch.answering = answering;
        watch.landed = 0;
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

    fn watch_held(&mut self, key: u64) {
        let now = self.now;
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return;
        };
        let since = *watch.held_since.get_or_insert(now);
        if now >= since + HELD_FOR {
            self.end_watch(key, "a failed run waits for an approval", true);
        }
    }

    fn watch_left(&mut self, key: u64, tab: usize) {
        let paged = self.prs.pages_in(tab) > 1;
        if let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key && paged && !watch.missed)
        {
            watch.missed = true;
            return;
        }
        self.read_watched_state(key);
    }

    fn read_watched_state(&mut self, key: u64) {
        if let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key && !watch.left && !watch.merged)
        {
            watch.left = true;
            self.outbox.push(Request::PrState {
                repo: watch.target.repo.clone(),
                number: watch.target.number,
            });
        }
    }

    pub(in crate::app) fn receive_pr_state(
        &mut self,
        repo: &str,
        number: u64,
        result: &Result<PrState, crate::sources::failure::Failure>,
    ) {
        let key = pull_key(repo, number);
        if !self
            .watches
            .iter()
            .any(|watch| watch.target.key() == key && watch.left)
        {
            return;
        }
        match result {
            Ok(PrState::Merged) => self.watch_merged(key),
            _ if self.watch_writing(key) => {
                if let Some(watch) = self
                    .watches
                    .iter_mut()
                    .find(|watch| watch.target.key() == key)
                {
                    watch.left = false;
                    watch.failed_reads = 0;
                }
            }
            Err(_) => {
                let Some(watch) = self
                    .watches
                    .iter_mut()
                    .find(|watch| watch.target.key() == key)
                else {
                    return;
                };
                watch.left = false;
                if watch.kept {
                    return;
                }
                watch.failed_reads += 1;
                if watch.failed_reads > 1 {
                    self.end_watch(key, "it left My PRs", false);
                }
            }
            Ok(PrState::Open) if self.watch_waits_for_its_page(key) => {}
            Ok(PrState::Open) if self.watch_pages_on(key) => {}
            Ok(PrState::Open) if self.watch_walks_failed(key) => {
                self.end_watch(key, "its page of My PRs keeps failing", false);
            }
            Ok(_) => self.end_watch(key, "it left My PRs", false),
        }
    }

    fn watch_pages_on(&mut self, key: u64) -> bool {
        let Some(watch) = self
            .watches
            .iter_mut()
            .find(|watch| watch.target.key() == key)
        else {
            return false;
        };
        let tab = watch.tab;
        if !self.prs.more_in(tab) {
            return false;
        }
        let failed = self
            .prs
            .tab(tab)
            .is_some_and(|column| column.error.is_some());
        if failed {
            watch.failed_walks += 1;
            if watch.failed_walks > 1 {
                return false;
            }
        }
        watch.left = false;
        if !failed && self.prs.ask_more_in(tab) {
            self.outbox.push(Request::MorePrs(tab));
        }
        true
    }

    fn watch_waits_for_its_page(&mut self, key: u64) -> bool {
        self.watches
            .iter_mut()
            .find(|watch| watch.target.key() == key && watch.kept)
            .map(|watch| watch.left = false)
            .is_some()
    }

    fn watch_walks_failed(&self, key: u64) -> bool {
        self.watches
            .iter()
            .any(|watch| watch.target.key() == key && watch.failed_walks > 1)
    }

    fn watch_writing(&self, key: u64) -> bool {
        self.watches
            .iter()
            .any(|watch| watch.target.key() == key && watch.sent.is_some())
    }

    fn watch_merged(&mut self, key: u64) {
        if let Some(index) = self
            .watches
            .iter()
            .position(|watch| watch.target.key() == key)
        {
            let watch = &mut self.watches[index];
            if watch.merged {
                return;
            }
            self.notice = Some(format!("#{} merged", watch.target.number));
            if matches!(watch.sent, Some(WriteKind::Merge(_))) {
                watch.merged = true;
            } else {
                self.watches.remove(index);
            }
        }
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
}
