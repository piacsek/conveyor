use conveyor::app::{Request, UpdateTarget};
use conveyor::model::prs::{MergeState, PullRequest, ReviewDecision};

use crate::helpers::{failing_pr, footer, reruns, still_watching, tall, watchable, watched};
use crate::support::prs;

#[test]
fn a_behind_pull_request_on_a_plain_base_ends_the_watch_asking_for_an_update() {
    let mut h = tall();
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
fn a_behind_pull_request_with_a_failed_check_on_a_plain_base_ends_without_a_rerun() {
    let mut failing = failing_pr(&[70]);
    failing.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: behind its base; update the branch"),
        "{}",
        footer(&h)
    );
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
