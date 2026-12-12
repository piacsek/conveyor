use crate::app::{App, FOLLOW_UP, Request, Stage};
use crate::model::prs::StatusChange;
use crate::sources::failure::FailureKind;

use crate::app::actions::WriteKind;
use crate::app::actions::refusal::{github_message, github_words, harmless, refused};

use super::STALE_REFRESHES;

impl App {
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
        let (number, tab, behind) = (watch.target.number, watch.tab, watch.behind);
        if watch.merged {
            self.watches.retain(|watch| watch.target.key() != key);
            self.clear_failure(Stage::Prs, key);
            self.notice = Some(format!("#{number} merged"));
            return;
        }
        let refusal = result.as_ref().err().map(github_message);
        if matches!(
            kind,
            WriteKind::Merge(_) | WriteKind::Status(_, StatusChange::Enqueue { .. })
        ) && refusal
            .as_ref()
            .is_some_and(|text| text.contains("pull request is already merged"))
        {
            self.clear_failure(Stage::Prs, key);
            self.land(key);
            if tab == self.stage(Stage::Prs).active_tab() {
                self.outbox.push(Request::Refresh(Stage::Prs, tab));
            } else {
                self.merge_landing.push((key, tab, false));
                self.outbox.push(Request::RefreshOnce(Stage::Prs, tab));
            }
            self.watches.retain(|watch| watch.target.key() != key);
            self.notice = Some(format!("#{number} merged"));
            return;
        }
        let harmless = refusal.and_then(|text| harmless(kind, &text));
        let enqueued = matches!(kind, WriteKind::Status(_, StatusChange::Enqueue { .. }))
            && (result.is_ok() || harmless.is_some());
        if enqueued
            && let Some(watch) = self
                .watches
                .iter_mut()
                .find(|watch| watch.target.key() == key)
        {
            watch.seen = watch.answering.take();
            watch.landed = STALE_REFRESHES;
        }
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
                let enqueue = matches!(kind, WriteKind::Status(_, StatusChange::Enqueue { .. }));
                let reason = if behind && enqueue && failure.kind() == FailureKind::Other {
                    format!("{}: {}", refused(true), github_words(failure))
                } else {
                    refused(enqueue)
                };
                self.end_watch(key, &reason, false);
            }
            _ if tab != self.stage(Stage::Prs).active_tab() => {
                self.merge_landing.push((key, tab, false));
            }
            _ => {}
        }
    }
}
