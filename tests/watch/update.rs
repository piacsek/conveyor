use conveyor::app::{Input, Request, UpdateTarget};
use conveyor::config::{Config, UpdateMethod};
use conveyor::model::prs::{BranchUpdate, MergeState, PullRequest, ReviewDecision};
use conveyor::sources::failure::Failure;

use crate::helpers::{footer, still_watching, tall, watchable, watched};
use crate::support::{Harness, prs, update_target};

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
fn an_up_to_date_answer_waits_for_the_next_result() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(still_watching(&mut h));

    h.run(vec![prs(vec![behind()])]).unwrap();

    assert_eq!(updates(&h).len(), 2);
}

#[test]
fn each_update_spends_a_retry() {
    let mut config = Config::default();
    config.prs.watch_retries = 1;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![behind()]),
        answer(Ok(BranchUpdate::UpToDate)),
        prs(vec![behind()]),
    ])
    .unwrap();

    assert_eq!(updates(&h).len(), 1);
    assert!(
        footer(&h).contains("stopped watching #4821: no retries left after 1 try"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! watch failed: no retries left a"),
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
