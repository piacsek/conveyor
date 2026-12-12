use std::io;

use conveyor::app::{Input, MergeTarget, Request, Stage};
use conveyor::config::Config;
use conveyor::model::prs::{MergeState, PullRequest, ReviewDecision, StatusChange};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    footer, status_answer, statuses, still_watching, tall, two_tabs, watchable, watched,
};
use crate::support::{Harness, key, merge_target, prs, prs_in};

#[test]
fn starting_a_watch_sends_nothing_even_where_auto_merge_is_allowed() {
    let mut h = tall();

    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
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
fn the_watch_confirm_says_it_updates_a_behind_branch() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("up to 5 times. On a base without a merge queue it also"),
        "{screen}"
    );
    assert!(
        screen.contains("updates a behind branch, which spends a retry."),
        "{screen}"
    );
}

#[test]
fn with_rebase_updates_the_watch_confirm_says_it_stops_on_a_behind_branch() {
    let mut config = Config::default();
    config.prs.update_method = conveyor::config::UpdateMethod::Rebase;
    let mut h = conveyor_harness(config);

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("On a base without a merge queue it stops"),
        "{screen}"
    );
    assert!(screen.contains("if its branch falls behind."), "{screen}");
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
fn with_auto_merge_on_and_no_merge_queue_the_watch_leaves_the_merge_to_github() {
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
fn a_merge_refused_as_already_merged_ends_the_watch_as_merged_without_a_mark() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        merge_answer(Err(
            "GraphQL: Pull Request is already merged (mergePullRequest)"
                .to_string()
                .into(),
        )),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert_eq!(h.app.merge_landing.len(), 1);
    assert!(!still_watching(&mut h));
}

#[test]
fn a_merge_refused_as_already_merged_refreshes_my_prs() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![prs(vec![ready()])]).unwrap();
    h.requests.clear();

    h.run(vec![merge_answer(Err(
        "GraphQL: Pull Request is already merged (mergePullRequest)"
            .to_string()
            .into(),
    ))])
    .unwrap();

    assert!(
        h.requests.contains(&Request::Refresh(Stage::Prs, 0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn the_watch_s_merge_answering_after_a_result_read_merged_keeps_saying_merged() {
    let mut merged = ready();
    merged.state = conveyor::model::prs::PrState::Merged;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        prs(vec![merged]),
        merge_answer(Ok(())),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
}

#[test]
fn a_state_read_answering_open_while_the_merge_is_in_flight_waits_for_the_merge() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        prs(vec![watchable(4830, "Other")]),
        Ok(Input::PrState {
            repo: "acme/webapp".to_string(),
            number: 4821,
            result: Ok(conveyor::model::prs::PrState::Open),
        }),
        merge_answer(Ok(())),
    ])
    .unwrap();

    assert!(
        footer(&h).starts_with("#4821 merged by its watch "),
        "{}",
        footer(&h)
    );
}

#[test]
fn failed_state_reads_while_the_merge_is_in_flight_wait_for_the_merge() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![ready()]),
        prs(vec![watchable(4830, "Other")]),
        state_answer(Err("gh: HTTP 502".to_string().into())),
        prs(vec![watchable(4830, "Other")]),
        state_answer(Err("gh: HTTP 502".to_string().into())),
    ])
    .unwrap();
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));

    h.run(vec![merge_answer(Ok(()))]).unwrap();

    assert!(
        footer(&h).starts_with("#4821 merged by its watch "),
        "{}",
        footer(&h)
    );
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
fn unwatch_still_works_once_auto_merge_is_on() {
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

fn state_answer(result: Result<conveyor::model::prs::PrState, Failure>) -> io::Result<Input> {
    Ok(Input::PrState {
        repo: "acme/webapp".to_string(),
        number: 4821,
        result,
    })
}
