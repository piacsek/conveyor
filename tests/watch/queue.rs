use conveyor::config::Config;
use conveyor::model::health::EventKind;
use conveyor::model::prs::{MergeState, ReviewDecision};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    enqueue, failing_pr, footer, left, queued, reruns, status_answer, statuses, still_watching,
    tall, watchable, watched,
};
use crate::support::{Harness, NOW, fetching, key, prs, tick_at};
use conveyor::app::Stage;

#[test]
fn the_popup_offers_to_watch_a_queued_pull_request() {
    let mut h = Harness::with_size(160, 30);

    h.run(vec![prs(vec![queued()]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(h.screen().contains("w  watch"), "{}", h.screen());
    assert!(!h.screen().contains("w  watch ·"), "{}", h.screen());
}

#[test]
fn a_watched_pull_request_in_the_merge_queue_keeps_being_watched() {
    let mut queued_failing = failing_pr(&[70]);
    queued_failing.queue_position = Some(1);
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![queued_failing])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn a_kick_by_failing_checks_adds_it_back_to_the_merge_queue() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Kicked, NOW + 60)])])
        .unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_kick_with_no_retries_left_ends_the_watch_with_a_mark() {
    let mut h = with_retries(1);
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(enqueue(), Ok(())),
        tick_at(NOW + 120),
        fetching(Stage::Prs),
        prs(vec![queued()]),
        fetching(Stage::Prs),
        prs(vec![left(EventKind::Kicked, NOW + 180)]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);
    assert!(
        footer(&h).contains("stopped watching #4821: no retries left after 1 try"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! watch failed: no retries left a…"),
        "{}",
        h.screen()
    );
}

#[test]
fn with_retries_off_a_kick_ends_the_watch() {
    let mut h = with_retries(0);
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Kicked, NOW + 60)])])
        .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(!still_watching(&mut h));
}

#[test]
fn a_removal_for_any_other_reason_ends_the_watch_without_a_mark() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Removed, NOW + 60)])])
        .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: it left the merge queue"),
        "{}",
        footer(&h)
    );
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
}

#[test]
fn a_kick_dated_before_the_watch_by_conveyor_s_clock_still_spends_a_retry() {
    let mut h = with_retries(0);
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Kicked, NOW - 60)])])
        .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(!still_watching(&mut h));
}

#[test]
fn a_kick_is_added_back_whatever_auto_merge_reads() {
    let mut kicked = left(EventKind::Kicked, NOW - 60);
    kicked.auto_merge = true;
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![kicked])]).unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_re_add_that_timed_out_and_did_not_happen_spends_another_retry() {
    let mut h = with_retries(2);
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        enqueue_timed_out(),
        fetching(Stage::Prs),
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 2);
}

#[test]
fn a_queue_event_there_when_the_watch_started_is_history_and_gets_one_free_enqueue() {
    let mut h = with_retries(0);
    watched(&mut h, left(EventKind::Removed, NOW - 600));

    h.run(vec![prs(vec![left(EventKind::Removed, NOW - 600)])])
        .unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_kick_on_a_base_without_a_merge_queue_is_merged_not_enqueued() {
    let mut kicked = left(EventKind::Kicked, NOW + 60);
    kicked.merge_queue_enabled = false;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![kicked])]).unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert_eq!(merges(&h), 1);
}

#[test]
fn watching_a_queued_pull_request_sends_no_auto_merge() {
    let mut allowed = queued();
    allowed.merge_state = MergeState::Blocked;
    allowed.can_enable_auto_merge = true;
    let mut h = tall();

    h.run(vec![
        prs(vec![allowed]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn an_enqueue_refused_as_already_queued_keeps_watching_without_a_mark() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request is already queued to merge (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn an_enqueue_refused_as_already_in_the_merge_queue_keeps_watching_without_a_mark() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request is already in the merge queue (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn an_enqueue_refused_as_already_added_to_the_merge_queue_keeps_watching_without_a_mark() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request has already been added to the merge queue (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn an_enqueue_refused_as_already_merged_ends_the_watch_as_merged_without_a_mark() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request is already merged (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(!still_watching(&mut h));
}

#[test]
fn an_enqueue_refused_as_already_merged_waits_for_my_prs_to_catch_up() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request is already merged (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert_eq!(h.app.merge_landing.len(), 1);
}

#[test]
fn an_enqueue_refused_as_already_merged_refreshes_my_prs() {
    let mut h = tall();
    watched(&mut h, queued());
    h.run(vec![prs(vec![left(EventKind::Kicked, NOW + 60)])])
        .unwrap();
    h.requests.clear();

    h.run(vec![status_answer(
        enqueue(),
        Err("GraphQL: Pull request is already merged (enqueuePullRequest)"),
    )])
    .unwrap();

    assert!(
        h.requests.contains(&conveyor::app::Request::Refresh(
            conveyor::app::Stage::Prs,
            0
        )),
        "{:?}",
        h.requests
    );
}

#[test]
fn an_enqueue_refused_for_something_else_already_merged_ends_the_watch_as_refused() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: The base branch has already merged a conflicting change (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it could not be added to the merge queue"),
        "{}",
        footer(&h)
    );
}

#[test]
fn an_enqueue_refused_with_several_errors_takes_no_queue_from_their_mutation_names() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("GraphQL: Pull request was already closed (enqueuePullRequest), Head commit is missing (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it could not be added to the merge queue"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_new_removal_dated_before_the_watch_by_conveyor_s_clock_still_ends_it() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Removed, NOW - 600)])])
        .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: it left the merge queue"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_last_queue_event_that_is_an_add_waits() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![left(EventKind::Queued, NOW + 60)])])
        .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn a_kicked_pull_request_that_is_not_mergeable_waits() {
    let mut blocked = left(EventKind::Kicked, NOW + 60);
    blocked.merge_state = MergeState::Blocked;
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![blocked])]).unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn a_behind_pull_request_on_a_merge_queue_base_is_added_to_the_queue() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind])]).unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_behind_pull_request_kicked_from_the_merge_queue_is_added_back() {
    let mut behind = left(EventKind::Kicked, NOW + 60);
    behind.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![prs(vec![behind])]).unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn watching_a_behind_pull_request_on_a_merge_queue_base_sends_nothing_at_the_start() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    behind.can_enable_auto_merge = true;
    let mut h = tall();

    h.run(vec![
        prs(vec![behind]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn an_approved_behind_pull_request_on_a_merge_queue_base_is_added_to_the_queue() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    behind.review = ReviewDecision::Approved;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind])]).unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enqueue());
}

#[test]
fn a_behind_pull_request_with_an_unknown_review_on_a_merge_queue_base_waits() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    behind.review = ReviewDecision::Unknown;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind])]).unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn a_refused_enqueue_of_a_behind_pull_request_ends_the_watch_with_github_s_reason() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind]),
        status_answer(
            enqueue(),
            Err("GraphQL: A conversation must be resolved (enqueuePullRequest)"),
        ),
    ])
    .unwrap();

    assert!(
        footer(&h).contains(
            "stopped watching #4821: it could not be added to the merge queue: GraphQL: A conversation must be resolved "
        ),
        "{}",
        footer(&h)
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn an_unapproved_behind_pull_request_on_a_merge_queue_base_waits() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    behind.review = ReviewDecision::ReviewRequired;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind])]).unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn watching_an_unapproved_behind_pull_request_on_a_merge_queue_base_sends_nothing_at_the_start() {
    let mut behind = queued();
    behind.queue_position = None;
    behind.merge_state = MergeState::Behind;
    behind.review = ReviewDecision::ReviewRequired;
    behind.can_enable_auto_merge = true;
    let mut h = tall();

    h.run(vec![
        prs(vec![behind]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn a_refresh_still_showing_the_kick_after_the_re_add_landed_waits() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(enqueue(), Ok(())),
        fetching(Stage::Prs),
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn a_refresh_not_showing_a_landed_enqueue_yet_waits() {
    let mut not_yet = queued();
    not_yet.queue_position = None;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![not_yet.clone()]),
        status_answer(enqueue(), Ok(())),
        fetching(Stage::Prs),
        prs(vec![not_yet]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn a_landed_enqueue_still_not_shown_after_two_refreshes_is_sent_again() {
    let mut not_yet = queued();
    not_yet.queue_position = None;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![
        prs(vec![not_yet.clone()]),
        status_answer(enqueue(), Ok(())),
        fetching(Stage::Prs),
        prs(vec![not_yet.clone()]),
        fetching(Stage::Prs),
        prs(vec![not_yet.clone()]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 1);

    h.run(vec![fetching(Stage::Prs), prs(vec![not_yet])])
        .unwrap();

    assert_eq!(statuses(&h).len(), 2);
}

#[test]
fn a_new_kick_after_a_landed_re_add_is_added_back() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(enqueue(), Ok(())),
        fetching(Stage::Prs),
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        fetching(Stage::Prs),
        prs(vec![left(EventKind::Kicked, NOW + 180)]),
    ])
    .unwrap();

    assert_eq!(statuses(&h).len(), 2);
}

fn with_retries(retries: u32) -> Harness {
    let mut config = Config::default();
    config.prs.watch_retries = retries;
    Harness::with_config(160, 20, config)
}

fn enqueue_timed_out() -> std::io::Result<conveyor::app::Input> {
    Ok(conveyor::app::Input::StatusChanged(
        conveyor::app::StatusTarget {
            number: 4821,
            repo: "acme/webapp".to_string(),
            title: "Retry hooks".to_string(),
            head_oid: "8c1f2a7d4821".to_string(),
            change: enqueue(),
        },
        Err(Failure::unanswered("may be in the queue", 60)),
    ))
}

fn merges(h: &Harness) -> usize {
    h.requests
        .iter()
        .filter(|request| matches!(request, conveyor::app::Request::Merge(_)))
        .count()
}
