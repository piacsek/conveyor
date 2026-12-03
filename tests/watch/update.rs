use conveyor::app::{Input, Request, UpdateTarget};
use conveyor::config::UpdateMethod;
use conveyor::model::prs::{BranchUpdate, MergeState, PullRequest};
use conveyor::sources::failure::Failure;

use crate::helpers::{footer, still_watching, tall, watchable, watched};
use crate::support::{prs, update_target};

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
