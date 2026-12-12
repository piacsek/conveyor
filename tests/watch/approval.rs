use conveyor::app::Request;
use conveyor::model::prs::{Check, CheckConclusion, CheckState, MergeState};

use crate::helpers::{
    failing, failing_pr, footer, reruns, still_watching, tall, watchable, watched,
};
use crate::support::{NOW, prs, tick_at};

#[test]
fn a_failed_run_beside_a_job_awaiting_an_approval_is_rerun() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail.push(awaiting("deploy", 80, true));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn a_failed_run_held_open_by_an_approval_keeps_waiting_at_first() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![held(&[70])])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_failed_run_held_open_for_29_minutes_still_waits() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![held(&[70])]),
        tick_at(NOW + 29 * 60),
        prs(vec![held(&[70])]),
    ])
    .unwrap();

    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_failed_run_held_open_for_30_minutes_ends_the_watch_with_a_mark() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![held(&[70])]),
        tick_at(NOW + 30 * 60),
        prs(vec![held(&[70])]),
    ])
    .unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).starts_with("stopped watching #4821: a failed run waits for an approval "),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! watch failed: a failed run wa"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_held_run_that_was_let_go_starts_its_wait_again() {
    let mut running = held(&[70]);
    running.checks_detail[0].run_awaits_approval = false;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![held(&[70])]),
        tick_at(NOW + 20 * 60),
        prs(vec![running]),
        tick_at(NOW + 40 * 60),
        prs(vec![held(&[70])]),
    ])
    .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_held_run_leaves_another_failed_run_to_be_rerun() {
    let mut pull = held(&[70]);
    pull.checks_detail.push(failing("lint", 90));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![90]);
}

#[test]
fn a_failed_run_with_a_job_still_running_beside_the_approval_waits() {
    let mut pull = held(&[70]);
    pull.checks_detail[0].run_awaits_approval = false;
    pull.checks_detail.push(awaiting("e2e", 70, false));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn a_green_pull_request_with_a_job_awaiting_an_approval_waits() {
    let mut pull = watchable(4821, "Retry hooks");
    pull.merge_state = MergeState::Clean;
    pull.checks = CheckState::Pending;
    pull.checks_detail = vec![awaiting("deploy", 80, true)];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(
        !h.requests
            .iter()
            .any(|request| matches!(request, Request::Merge(_))),
        "{:?}",
        h.requests
    );
    assert!(still_watching(&mut h));
}

fn held(runs: &[u64]) -> conveyor::model::prs::PullRequest {
    let mut pull = failing_pr(runs);
    for check in &mut pull.checks_detail {
        check.run_finished = false;
        check.run_awaits_approval = true;
    }
    for run in runs {
        pull.checks_detail.push(awaiting("deploy", *run, true));
    }
    pull
}

fn awaiting(name: &str, run_id: u64, approval: bool) -> Check {
    Check {
        name: name.to_string(),
        conclusion: CheckConclusion::Pending,
        run_id: Some(run_id),
        awaiting_approval: approval,
        run_awaits_approval: approval,
        ..Check::default()
    }
}
