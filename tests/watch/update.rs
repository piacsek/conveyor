use conveyor::app::{Input, Request, Stage, UpdateTarget};
use conveyor::config::{Config, UpdateMethod};
use conveyor::model::prs::{
    BranchUpdate, Check, CheckConclusion, MergeState, PullRequest, ReviewDecision,
};
use conveyor::sources::failure::Failure;

use crate::helpers::{footer, still_watching, tall, two_tabs, watchable, watched};
use crate::support::{Harness, NOW, key, prs, prs_in, tick_at, update_target};
use ratatui::crossterm::event::KeyCode;

#[test]
fn a_behind_pull_request_on_a_plain_base_has_its_branch_updated() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind()])]).unwrap();

    let sent = updates(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].number, 4821);
    assert_eq!(sent[0].head_oid, "8c1f2a7d4821");
    assert_eq!(sent[0].method, UpdateMethod::Merge);
    assert!(footer(&h).contains("updating #4821"), "{}", footer(&h));
}

#[test]
fn an_up_to_date_branch_is_updated_again_once_its_merge_state_moves() {
    let mut blocked = behind();
    blocked.merge_state = MergeState::Blocked;
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 10),
        prs(vec![blocked]),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 2);
}

#[test]
fn stale_behind_results_after_an_up_to_date_answer_send_nothing_and_cost_nothing() {
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 10),
        prs(vec![behind()]),
        prs(vec![behind()]),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn each_update_spends_a_retry() {
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    let mut still_behind = behind();
    still_behind.head_oid = "5e9b0c3f4821".to_string();
    still_behind.checks_detail = vec![passed("test")];
    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![still_behind]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(
        footer(&h).contains("stopped watching #4821: behind its base; no retries left after 1 try"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! watch failed: behind its base"),
        "{}",
        h.screen()
    );
}

#[test]
fn with_rebase_updates_a_behind_watch_ends_with_a_mark() {
    let mut config = Config::default();
    config.prs.update_method = UpdateMethod::Rebase;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind()])]).unwrap();

    assert!(updates(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: behind its base; update the branch"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! watch failed: behind its base"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_behind_pull_request_still_needing_a_review_on_a_plain_base_waits() {
    let mut waiting = behind();
    waiting.review = ReviewDecision::ReviewRequired;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![waiting])]).unwrap();

    assert!(updates(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn an_update_that_hits_conflicts_ends_the_watch() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Conflicts)),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: has conflicts with its base"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! update failed: has conflicts"),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn an_update_refused_ends_the_watch_with_its_own_mark() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err("Resource not accessible by integration"
            .to_string()
            .into())),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: its update failed"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! update failed: Resource"),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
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
fn an_updated_branch_moves_the_watch_to_its_new_head() {
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    updated.checks_detail = vec![passed("test")];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_result_fetched_before_the_update_answered_sends_nothing_more() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        prs(vec![behind()]),
        tick_at(NOW + 10),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn the_first_result_right_after_an_update_is_not_judged() {
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 9),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn the_first_result_right_after_an_up_to_date_answer_sends_nothing_more() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 9),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
}

#[test]
fn the_first_result_right_after_an_update_timed_out_sends_nothing_more() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 9),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
}

#[test]
fn with_retries_off_a_behind_watch_ends_naming_why() {
    let mut config = Config::default();
    config.prs.watch_retries = 0;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind()])]).unwrap();

    assert!(updates(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains(
            "stopped watching #4821: behind its base; retries are off (prs.watch_retries = 0)"
        ),
        "{}",
        footer(&h)
    );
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
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    let mut checked = updated.clone();
    checked.checks_detail = vec![passed("test")];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![prs(vec![checked])]).unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_branch_updated_by_hand_on_a_watched_pull_request_keeps_the_watch() {
    let mut updated = watchable(4821, "Retry hooks");
    updated.head_oid = "5e9b0c3f4821".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
    assert!(still_watching(&mut h));
}

#[test]
fn a_timed_out_update_that_landed_keeps_the_watch_on_the_new_head() {
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
    assert!(still_watching(&mut h));
}

#[test]
fn a_head_with_no_checks_after_an_update_is_merged_on_the_second_result() {
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated.clone()]),
        tick_at(NOW + 20),
        prs(vec![updated.clone()]),
        prs(vec![updated]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_new_head_shown_before_the_update_answered_is_the_watch_s_own() {
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    updated.checks_detail = vec![passed("test")];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        prs(vec![updated.clone()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_new_head_shown_while_a_hand_update_runs_keeps_the_watch() {
    let mut waiting = behind();
    waiting.review = ReviewDecision::ReviewRequired;
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    updated.checks_detail = vec![passed("test")];
    let mut h = tall();
    watched(&mut h, waiting);

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        prs(vec![updated.clone()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    let sent = merges(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].head_oid, "5e9b0c3f4821");
}

#[test]
fn a_hand_update_that_timed_out_keeps_the_watch_on_the_new_head() {
    let mut waiting = behind();
    waiting.review = ReviewDecision::ReviewRequired;
    let mut updated = waiting.clone();
    updated.head_oid = "5e9b0c3f4821".to_string();
    let mut h = tall();
    watched(&mut h, waiting);

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        answer(Err(Failure::unanswered("may be updated", 60))),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_head_moved_to_by_a_hand_update_waits_for_its_checks_from_the_move() {
    let mut waiting = behind();
    waiting.review = ReviewDecision::ReviewRequired;
    let mut updated = behind();
    updated.head_oid = "5e9b0c3f4821".to_string();
    updated.merge_state = MergeState::Clean;
    let mut h = tall();
    watched(&mut h, waiting);

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        answer(Ok(BranchUpdate::Updated)),
        prs(vec![updated.clone()]),
        tick_at(NOW + 10),
        prs(vec![updated]),
    ])
    .unwrap();

    assert!(merges(&h).is_empty(), "{:?}", h.requests);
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
        tick_at(NOW + 10),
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
fn a_second_up_to_date_answer_on_the_same_head_costs_its_retry() {
    let mut blocked = behind();
    blocked.merge_state = MergeState::Blocked;
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 10),
        prs(vec![blocked.clone()]),
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 20),
        prs(vec![blocked]),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 2);
    assert!(
        footer(&h).contains("stopped watching #4821: behind its base; no retries left"),
        "{}",
        footer(&h)
    );
}

fn passed(name: &str) -> Check {
    Check {
        name: name.to_string(),
        conclusion: CheckConclusion::Success,
        ..Check::default()
    }
}

fn merges(h: &crate::support::Harness) -> Vec<conveyor::app::MergeTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Merge(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}

fn answer(result: Result<BranchUpdate, Failure>) -> std::io::Result<Input> {
    Ok(Input::BranchUpdated(
        update_target(4821, "Retry hooks", UpdateMethod::Merge),
        result,
    ))
}

fn behind() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.merge_state = MergeState::Behind;
    pull
}

fn updates(h: &crate::support::Harness) -> Vec<UpdateTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::UpdateBranch(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}
