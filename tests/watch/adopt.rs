use conveyor::app::{MergeTarget, Request, Stage};
use conveyor::config::{Config, UpdateMethod};
use conveyor::model::prs::{
    BranchUpdate, Check, CheckConclusion, MergeState, PullRequest, ReviewDecision,
};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;

use crate::behind::{answer, behind};
use crate::helpers::{footer, still_watching, tall, two_tabs, watchable, watched};
use crate::support::{Harness, NOW, key, prs, prs_in, prs_paged, prs_partly, tick_at};

#[test]
fn an_updated_branch_moves_the_watch_to_its_new_head() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 60),
        prs(vec![new_head(true)]),
        tick_at(NOW + 120),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_result_still_on_the_old_head_after_an_update_sends_nothing_more() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![behind()]),
        tick_at(NOW + 20),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn an_update_whose_head_never_shows_lets_the_watch_go_on_after_a_minute() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![behind()]),
        tick_at(NOW + 59),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 1);

    h.run(vec![tick_at(NOW + 60), prs(vec![behind()])]).unwrap();

    assert_eq!(updates_sent(&h), 2);
}
#[test]
fn an_update_whose_head_shows_late_is_still_adopted() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![behind()]),
        tick_at(NOW + 20),
        prs(vec![behind()]),
        tick_at(NOW + 30),
        prs(vec![behind()]),
        tick_at(NOW + 40),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 1);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_row_kept_on_the_old_head_from_a_page_that_failed_does_not_close_the_wait_for_the_new_head() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let on_page_two = |pull| prs_paged(0, vec![watchable(4830, "Other"), pull], 46, 2);

    h.run(vec![
        on_page_two(behind()),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 70),
        prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504"),
        tick_at(NOW + 80),
        on_page_two(new_head(true)),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 1);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_status_reported_right_after_the_move_does_not_open_the_merge() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![new_head(true)]),
        tick_at(NOW + 69),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![tick_at(NOW + 70), prs(vec![new_head(true)])])
        .unwrap();

    assert_eq!(merges(&h).len(), 1);
}

#[test]
fn a_head_with_no_checks_after_an_update_waits_two_minutes_from_the_move_for_its_merge() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![new_head(false)]),
        tick_at(NOW + 60),
        prs(vec![new_head(false)]),
        tick_at(NOW + 129),
        prs(vec![new_head(false)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![tick_at(NOW + 130), prs(vec![new_head(false)])])
        .unwrap();

    assert_eq!(merges(&h).len(), 1);
}

#[test]
fn a_head_first_shown_long_after_the_update_is_not_merged_on_that_result() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 130),
        prs(vec![new_head(false)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn a_hand_update_answered_up_to_date_after_the_window_adopts_no_new_head() {
    let mut pushed = waiting();
    pushed.head_oid = "77aa01de4821".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 60),
        prs(vec![waiting()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 70),
        prs(vec![pushed]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 2);
    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn an_up_to_date_answer_after_a_timed_out_update_adopts_the_late_head() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 60),
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 70),
        prs(vec![new_head(true)]),
        tick_at(NOW + 130),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 2);
    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn an_up_to_date_answer_after_an_update_whose_head_showed_late_adopts_it() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 60),
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 70),
        prs(vec![new_head(true)]),
        tick_at(NOW + 130),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    assert_eq!(updates_sent(&h), 2);
    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_watch_s_update_on_a_hidden_tab_refreshes_that_tab_once() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        key(KeyCode::Tab),
        prs_in(0, vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
    ])
    .unwrap();

    assert!(
        h.requests.contains(&Request::RefreshOnce(Stage::Prs, 0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn a_watch_s_update_timing_out_on_a_hidden_tab_refreshes_that_tab_once() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        key(KeyCode::Tab),
        prs_in(0, vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
    ])
    .unwrap();

    assert!(
        h.requests.contains(&Request::RefreshOnce(Stage::Prs, 0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn a_new_head_with_no_check_reported_yet_is_not_merged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![new_head(false)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![tick_at(NOW + 70), prs(vec![new_head(true)])])
        .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn results_right_after_the_move_do_not_count_towards_a_merge() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![new_head(false)]),
        tick_at(NOW + 12),
        prs(vec![new_head(false)]),
        tick_at(NOW + 14),
        prs(vec![new_head(false)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn a_new_head_shown_before_the_update_answered_is_the_watch_s_own() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        prs(vec![new_head(true)]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 60),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_push_after_an_adopted_head_still_ends_the_watch() {
    let mut adopted = new_head(false);
    adopted.merge_state = MergeState::Blocked;
    let mut pushed = adopted.clone();
    pushed.head_oid = "77aa01de4821".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        prs(vec![adopted]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![pushed]),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_new_head_shown_while_a_hand_update_runs_ends_the_watch() {
    let mut h = tall();
    watched(&mut h, waiting());

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        prs(vec![new_head(true)]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn an_update_that_timed_out_keeps_watching() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
    ])
    .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_timed_out_update_that_landed_keeps_the_watch_on_the_new_head() {
    let mut landed = new_head(false);
    landed.merge_state = MergeState::Blocked;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 10),
        prs(vec![landed]),
    ])
    .unwrap();

    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
    assert!(still_watching(&mut h));
}

#[test]
fn a_timed_out_update_that_did_not_land_stops_adopting_new_heads() {
    let mut old = behind();
    old.merge_state = MergeState::Blocked;
    let mut pushed = old.clone();
    pushed.head_oid = "5e9b0c3f4821".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 60),
        prs(vec![old]),
        prs(vec![pushed]),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_hand_update_that_timed_out_ends_the_watch_on_its_new_head() {
    let mut updated = waiting();
    updated.head_oid = "5e9b0c3f4821".to_string();
    let mut h = tall();
    watched(&mut h, waiting());

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        answer(Err(Failure::unanswered("may be updated", 60))),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_branch_rebased_by_hand_on_a_watched_pull_request_ends_the_watch() {
    let mut config = Config::default();
    config.prs.update_method = UpdateMethod::Rebase;
    let mut updated = watchable(4821, "Retry hooks");
    updated.head_oid = "5e9b0c3f4821".to_string();
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
}

fn new_head(checked: bool) -> PullRequest {
    let mut pull = behind();
    pull.head_oid = "5e9b0c3f4821".to_string();
    pull.merge_state = MergeState::Clean;
    if checked {
        pull.checks_detail = vec![Check {
            name: "test".to_string(),
            conclusion: CheckConclusion::Success,
            ..Check::default()
        }];
    }
    pull
}

fn waiting() -> PullRequest {
    let mut pull = behind();
    pull.review = ReviewDecision::ReviewRequired;
    pull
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

fn updates_sent(h: &Harness) -> usize {
    crate::behind::updates(h).len()
}
