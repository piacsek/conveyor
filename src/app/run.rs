use std::io;

use ratatui::Terminal;
use ratatui::backend::Backend;

use crate::model::prs::StatusChange;
use crate::open::Opener;
use crate::ui;

use super::{Action, App, Handoff, Input, Request, Stage};

fn attempt(app: &mut App, result: io::Result<()>) {
    if let Err(err) = result {
        app.notice = Some(err.to_string());
    }
}

pub fn run<B, O, R>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    inputs: impl Iterator<Item = io::Result<Input>>,
    opener: &O,
    mut request: R,
) -> io::Result<()>
where
    B: Backend,
    B::Error: Send + Sync + 'static,
    O: Opener,
    R: FnMut(Request),
{
    let mut inputs = inputs;
    let mut resuming = false;
    loop {
        terminal
            .draw(|frame| ui::draw(frame, app))
            .map_err(io::Error::other)?;
        let Some(input) = inputs.next() else {
            return Ok(());
        };
        match input? {
            Input::Tick(now) => {
                app.now = now;
                app.resume_compares();
                app.ask_for_hidden_watches();
                if let Some(ask) = app.memory_due() {
                    request(Request::Memory(ask));
                }
                if app.follow_up_due() {
                    request(app.refresh_request(Stage::Prs));
                }
            }
            Input::Resize => {}
            Input::Resumed => resuming = false,
            Input::Key(_) if resuming => {}
            Input::Fetching(stage, tab) => app.fetching(stage, tab),
            Input::Data(stage, tab, data) => {
                let landed_deploy = stage == Stage::Deployed && data.is_ok();
                if stage == Stage::Deployed && data.is_err() {
                    app.hot_failed(tab);
                }
                let shown_deploy = landed_deploy && tab == app.stage(stage).active_tab();
                app.receive(stage, tab, data);
                if shown_deploy {
                    app.usage_refreshed();
                }
                if landed_deploy {
                    for ask in app.hot_needed(tab) {
                        request(Request::Hot(ask));
                    }
                }
            }
            Input::Jobs(run_id, result) => app.receive_jobs(run_id, result),
            Input::Log(job_id, result) => app.receive_log(job_id, result),
            Input::BranchUpdated(target, result) => {
                if app.receive_branch_update(&target, &result) {
                    request(app.refresh_request(Stage::Prs));
                    app.follow_up_prs();
                }
            }
            Input::Merged(target, result) => {
                if app.receive_merged(&target, &result) {
                    request(app.refresh_request(Stage::Prs));
                    request(app.refresh_request(Stage::Queue));
                }
            }
            Input::StatusChanged(target, result) => {
                if let Some((stage, tab)) = app.receive_status(&target, &result) {
                    request(app.refresh_request(Stage::Prs));
                    if stage == Stage::Queue {
                        request(Request::RefreshOnce(Stage::Queue, tab));
                    } else if !matches!(
                        target.change,
                        StatusChange::Ready | StatusChange::Approve { .. }
                    ) {
                        request(app.refresh_request(Stage::Queue));
                    }
                    app.follow_up_prs();
                }
            }
            Input::CheckedOut(target, result) => app.receive_checkout(&target, &result),
            Input::Compared(ask, result) => app.receive_compare(ask, result),
            Input::PrState {
                repo,
                number,
                result,
            } => app.receive_pr_state(&repo, number, &result),
            Input::Synced(target, result) => {
                if let Some((stage, tab)) = app.receive_sync(&target, &result) {
                    if tab == app.stage(stage).active_tab() {
                        request(Request::Refresh(stage, tab));
                    } else {
                        request(Request::RefreshOnce(stage, tab));
                    }
                }
            }
            Input::Health(key, news) => {
                if let Some(key) = app.receive_health(key, news) {
                    request(Request::Health(key));
                }
            }
            Input::Memory(ask, result) => app.receive_memory(ask, result),
            Input::Usage(ask, result) => app.receive_usage(ask, result),
            Input::Hot(ask, result) => app.receive_hot(ask, result),
            Input::Rerun(result) => {
                if let Some((stage, tab)) = app.receive_rerun(result) {
                    if stage != Stage::Prs || tab == app.stage(stage).active_tab() {
                        request(Request::Refresh(stage, tab));
                    } else {
                        request(Request::RefreshOnce(stage, tab));
                    }
                    if stage == Stage::Prs {
                        app.follow_up_prs();
                    }
                }
            }
            Input::Key(key) => match app.handle_key(key) {
                Action::Quit => return Ok(()),
                Action::Open(url) => attempt(app, opener.open(&url)),
                Action::Copy(text) => attempt(app, opener.copy(&text)),
                Action::HandOver(handoff) => {
                    let held =
                        matches!(handoff, Handoff::TshLogin(_)).then(crate::sources::kube::hold);
                    let handover = opener.hand_over(&handoff);
                    drop(held);
                    attempt(app, handover.result);
                    if handover.left {
                        terminal.clear().map_err(io::Error::other)?;
                        resuming = true;
                        if matches!(handoff, Handoff::TshLogin(_)) {
                            request(app.refresh_request(Stage::Deployed));
                        }
                    }
                }
                Action::Refresh(stage) => request(app.refresh_request(stage)),
                Action::RefreshEach(stages) => {
                    for stage in stages {
                        request(app.refresh_request(*stage));
                    }
                }
                Action::Log {
                    repo,
                    run_id,
                    job_id,
                } => request(Request::Log {
                    repo,
                    run_id,
                    job_id,
                }),
                Action::Merge(target) => request(Request::Merge(target)),
                Action::UpdateBranch(target) => request(Request::UpdateBranch(target)),
                Action::Rerun { repo, run_ids } => request(Request::Rerun { repo, run_ids }),
                Action::ChangeStatus(target) => request(Request::ChangeStatus(target)),
                Action::Checkout(target) => request(Request::Checkout(target)),
                Action::Sync(target) => request(Request::Sync(target)),
                Action::Health(key) => request(Request::Health(key)),
                Action::RereadHealth(key) => request(Request::RereadHealth(key)),
                Action::Memory(ask) => request(Request::Memory(ask)),
                Action::Continue => {}
            },
        }
        app.settle_batch();
        for sent in std::mem::take(&mut app.outbox) {
            request(sent);
        }
        if let Some((repo, run_id)) = app.jobs_needed() {
            request(Request::Jobs { repo, run_id });
        }
        if let Some(ask) = app.usage_needed() {
            request(Request::Usage(ask));
        }
    }
}
