use conveyor::app::{Input, Request, UpdateTarget};
use conveyor::config::{Config, UpdateMethod};
use conveyor::model::prs::{BranchUpdate, MergeState, PullRequest, ReviewDecision};
use conveyor::sources::failure::Failure;

use crate::helpers::{failing_pr, footer, reruns, still_watching, tall, watchable, watched};
use crate::support::{Harness, NOW, prs, tick_at, update_target};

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
fn a_behind_pull_request_with_a_failed_check_is_updated_before_any_rerun() {
    let mut failing = failing_pr(&[70]);
    failing.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert_eq!(updates(&h).len(), 1);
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
fn a_result_fetched_before_the_update_answered_sends_nothing_more() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![behind()]), prs(vec![behind()])])
        .unwrap();

    assert_eq!(updates(&h).len(), 1);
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
fn stale_behind_results_after_an_up_to_date_answer_send_nothing() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 10),
        prs(vec![behind()]),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn a_lasting_behind_after_an_up_to_date_answer_is_updated_again_on_the_third_result() {
    let mut h = tall();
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

    assert_eq!(updates(&h).len(), 2);
}

#[test]
fn an_up_to_date_answer_for_a_head_the_watch_left_does_not_hold_the_new_one() {
    let mut adopted = behind();
    adopted.head_oid = "5e9b0c3f4821".to_string();
    adopted.checks_detail = vec![conveyor::model::prs::Check {
        name: "test".to_string(),
        conclusion: conveyor::model::prs::CheckConclusion::Success,
        ..conveyor::model::prs::Check::default()
    }];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        prs(vec![adopted.clone()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 60),
        prs(vec![adopted]),
    ])
    .unwrap();

    let sent = updates(&h);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].head_oid, "5e9b0c3f4821");
}

#[test]
fn an_up_to_date_branch_is_updated_again_once_its_merge_state_moves() {
    let mut blocked = behind();
    blocked.merge_state = MergeState::Blocked;
    let mut h = tall();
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
fn an_unknown_merge_state_after_an_up_to_date_answer_keeps_the_hold() {
    let mut unknown = behind();
    unknown.merge_state = MergeState::Unknown;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        tick_at(NOW + 10),
        prs(vec![unknown]),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
}

#[test]
fn a_moved_merge_state_inside_the_wait_after_an_up_to_date_answer_keeps_the_hold() {
    let mut blocked = behind();
    blocked.merge_state = MergeState::Blocked;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        prs(vec![blocked]),
        tick_at(NOW + 10),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
}

#[test]
fn an_up_to_date_answer_spends_its_retry() {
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

    assert_eq!(updates(&h).len(), 1);
    assert!(
        footer(&h).contains("stopped watching #4821: behind its base; no retries left after 1 try"),
        "{}",
        footer(&h)
    );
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
    assert!(still_watching(&mut h));
}

#[test]
fn a_timed_out_update_still_behind_after_the_wait_is_sent_again() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Err(Failure::unanswered("may be updated", 60))),
        tick_at(NOW + 60),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 2);
}

#[test]
fn each_update_spends_a_retry() {
    let mut still_behind = behind();
    still_behind.head_oid = "5e9b0c3f4821".to_string();
    still_behind.checks_detail = vec![conveyor::model::prs::Check {
        name: "test".to_string(),
        conclusion: conveyor::model::prs::CheckConclusion::Success,
        ..conveyor::model::prs::Check::default()
    }];
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::Updated)),
        tick_at(NOW + 60),
        prs(vec![still_behind.clone()]),
        tick_at(NOW + 120),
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

pub fn behind() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.merge_state = MergeState::Behind;
    pull
}

pub fn updates(h: &Harness) -> Vec<UpdateTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::UpdateBranch(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}

pub fn answer(result: Result<BranchUpdate, Failure>) -> std::io::Result<Input> {
    Ok(Input::BranchUpdated(
        update_target(4821, "Retry hooks", UpdateMethod::Merge),
        result,
    ))
}
