use std::io;

use conveyor::app::{Input, MergeTarget, Request, Stage};
use conveyor::config::Config;
use conveyor::model::prs::{CheckState, MergeState, PullRequest, ReviewDecision, StatusChange};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    footer, status_answer, statuses, still_watching, tall, two_tabs, waiting_for_approval,
    watchable, watched,
};
use crate::support::{Harness, key, merge_target, prs, prs_in};

#[test]
fn starting_a_watch_turns_auto_merge_on_where_github_allows_it() {
    let mut h = tall();

    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enable());
    assert!(footer(&h).contains("watching #4821"), "{}", footer(&h));
}

#[test]
fn starting_a_watch_with_auto_merge_already_on_sends_nothing() {
    let mut on = watchable(4821, "Retry hooks");
    on.auto_merge = true;
    on.can_disable_auto_merge = true;
    let mut h = tall();

    h.run(vec![
        prs(vec![on]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn the_watch_confirm_says_it_merges_once_the_checks_pass() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("It merges once its checks pass and reruns failing checks"),
        "{screen}"
    );
    assert!(screen.contains("│ up to 5 times."), "{screen}");
}

#[test]
fn with_no_retries_the_watch_confirm_says_nothing_is_rerun() {
    let mut config = Config::default();
    config.prs.watch_retries = 0;
    let mut h = conveyor_harness(config);

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("It merges once its checks pass; failing checks are not"),
        "{screen}"
    );
    assert!(screen.contains("│ rerun."), "{screen}");
}

#[test]
fn auto_merge_refused_at_the_start_ends_the_watch_with_its_own_mark() {
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    h.run(vec![status_answer(enable(), Err("auto-merge is off"))])
        .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: auto-merge could not be enabled"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! enable auto-merge failed"),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn auto_merge_enabled_at_the_start_keeps_watching() {
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    h.run(vec![status_answer(enable(), Ok(()))]).unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_green_mergeable_watched_pull_request_is_merged_pinned_to_its_head() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![ready()])]).unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].number, 4821);
    assert_eq!(sent[0].head_oid, "8c1f2a7d4821");
    assert_eq!(
        sent[0].method,
        Config::default().merge_method("acme/webapp")
    );
    assert!(footer(&h).contains("merging #4821…"), "{}", footer(&h));
}

#[test]
fn on_a_merge_queue_base_the_watch_adds_it_to_the_queue_instead() {
    let mut queue_base = ready();
    queue_base.merge_queue_enabled = true;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![queue_base])]).unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_job_waiting_for_an_approval_that_is_not_required_does_not_hold_the_merge() {
    let mut unstable = ready();
    unstable.merge_state = MergeState::Unstable;
    unstable.checks = CheckState::Pending;
    unstable.checks_detail = vec![waiting_for_approval("deploy", 80)];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![unstable])]).unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].number, 4821);
}

#[test]
fn a_review_still_required_keeps_the_watch_from_merging() {
    let mut blocked = ready();
    blocked.merge_state = MergeState::Blocked;
    blocked.review = ReviewDecision::ReviewRequired;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![blocked])]).unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn with_auto_merge_on_the_watch_leaves_the_merge_to_github() {
    let mut auto = ready();
    auto.auto_merge = true;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![auto])]).unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn the_watch_s_merge_going_through_ends_the_watch() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![ready()]), merge_answer(Ok(()))])
        .unwrap();

    assert!(
        footer(&h).starts_with("#4821 merged by its watch "),
        "{}",
        footer(&h)
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn the_watch_s_merge_refused_ends_the_watch_with_the_merge_s_mark() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        merge_answer(Err("Head branch was modified".to_string().into())),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: its merge failed"),
        "{}",
        footer(&h)
    );
    assert!(h.screen().contains("! merge failed"), "{}", h.screen());
    assert!(!still_watching(&mut h));
}

#[test]
fn the_watch_s_merge_timing_out_keeps_watching() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        merge_answer(Err(Failure::unanswered("may be merged", 60))),
    ])
    .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_result_fetched_before_the_watch_s_enqueue_answered_sends_nothing_more() {
    let mut queue_base = ready();
    queue_base.merge_queue_enabled = true;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![queue_base.clone()]),
        status_answer(enqueue(), Ok(())),
        prs(vec![queue_base]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);
}

#[test]
fn a_watch_on_a_hidden_tab_waits_for_a_fetch_of_its_own_tab_after_its_enqueue() {
    let mut queue_base = ready();
    queue_base.merge_queue_enabled = true;
    let mut h = Harness::with_config(160, 20, two_tabs(true));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        key(KeyCode::Char('2')),
        prs_in(0, vec![queue_base.clone()]),
        status_answer(enqueue(), Ok(())),
        Ok(Input::Fetching(Stage::Prs, 1)),
        prs_in(1, vec![]),
        prs_in(0, vec![queue_base]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);
}

#[test]
fn starting_a_watch_on_a_pull_request_that_can_merge_now_sends_no_auto_merge() {
    let mut clean = auto_mergeable();
    clean.merge_state = MergeState::Clean;
    let mut h = tall();

    h.run(vec![
        prs(vec![clean]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn auto_merge_refused_for_a_clean_status_keeps_watching() {
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    h.run(vec![status_answer(
        enable(),
        Err("GraphQL: Pull request is in clean status (enablePullRequestAutoMerge)"),
    )])
    .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn unwatch_still_works_once_the_watch_turned_auto_merge_on() {
    let mut on = auto_mergeable();
    on.can_enable_auto_merge = false;
    on.can_disable_auto_merge = true;
    on.auto_merge = true;
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
        status_answer(enable(), Ok(())),
        key(KeyCode::Char('S')),
        prs(vec![on]),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    assert!(
        footer(&h).starts_with("stopped watching #4821 "),
        "{}",
        footer(&h)
    );
}

#[test]
fn with_one_retry_the_watch_confirm_says_once() {
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = conveyor_harness(config);

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("It merges once its checks pass and reruns failing checks"),
        "{screen}"
    );
    assert!(screen.contains("│ once."), "{screen}");
}

#[test]
fn a_merge_that_timed_out_is_sent_again_only_for_a_retry() {
    let mut config = Config::default();
    config.prs.watch_retries = 0;
    let mut h = conveyor_harness(config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        merge_answer(Err(Failure::unanswered("may be merged", 60))),
        Ok(Input::Fetching(Stage::Prs, 0)),
        prs(vec![ready()]),
    ])
    .unwrap();

    assert_eq!(merges(&h).len(), 1);
    assert!(
        footer(&h).contains("stopped watching #4821: retries are off (prs.watch_retries = 0)"),
        "{}",
        footer(&h)
    );
}

#[test]
fn the_watch_confirm_goes_through_when_the_merge_state_moves_under_it() {
    let mut clean = auto_mergeable();
    clean.merge_state = MergeState::Clean;
    let mut h = tall();

    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        prs(vec![clean]),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(footer(&h).contains("watching #4821"), "{}", footer(&h));
    assert!(still_watching(&mut h));
}

#[test]
fn unwatching_a_watch_that_already_ended_does_not_claim_to_stop_it() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        key(KeyCode::Char('S')),
        merge_answer(Err("Head branch was modified".to_string().into())),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    assert!(
        !footer(&h).starts_with("stopped watching #4821 "),
        "{}",
        footer(&h)
    );
    assert!(h.screen().contains("! merge failed"), "{}", h.screen());
}

fn conveyor_harness(config: Config) -> Harness {
    Harness::with_config(160, 20, config)
}

fn auto_mergeable() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.can_enable_auto_merge = true;
    pull
}

fn enable() -> StatusChange {
    StatusChange::EnableAutoMerge {
        node_id: "PR_kwDOAcme4821".to_string(),
        method: Config::default().merge_method("acme/webapp"),
        head_oid: "8c1f2a7d4821".to_string(),
    }
}

fn ready() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.merge_state = MergeState::Clean;
    pull
}

fn enqueue() -> StatusChange {
    StatusChange::Enqueue {
        node_id: "PR_kwDOAcme4821".to_string(),
        head_oid: "8c1f2a7d4821".to_string(),
        jump: false,
    }
}

fn merge_answer(result: Result<(), Failure>) -> io::Result<Input> {
    Ok(Input::Merged(merge_target(4821, "Retry hooks"), result))
}

fn merges(h: &Harness) -> Vec<MergeTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Merge(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}
