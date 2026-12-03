use conveyor::app::{ApprovalTarget, Input, Request};
use conveyor::model::prs::{Check, CheckConclusion, PullRequest};

use crate::helpers::{
    failing_pr, footer, line_after, reruns, still_watching, tall, waiting_for_approval, watchable,
    watched,
};
use crate::support::prs;

#[test]
fn a_failed_check_beside_a_job_waiting_for_an_approval_is_rerun() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail.push(waiting_for_approval("deploy", 80));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn only_the_finished_run_is_rerun_beside_one_held_by_an_approval() {
    let mut pull = failing_pr(&[70, 80]);
    hold(&mut pull.checks_detail[0]);
    pull.checks_detail.push(waiting_for_approval("deploy", 70));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![80]);
}

#[test]
fn a_failure_held_by_a_waiting_job_asks_github_what_it_waits_for() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![held()]), prs(vec![held()])]).unwrap();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], asked(70));
    assert!(still_watching(&mut h));
}

#[test]
fn a_failure_held_by_an_approval_ends_the_watch_naming_the_job() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![held()]), answer(Ok(true))]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: deploy waits for an approval"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_failure_held_by_a_wait_timer_keeps_waiting() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![held()]), answer(Ok(false))]).unwrap();
    h.requests.clear();
    h.run(vec![prs(vec![held()])]).unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_failed_question_about_a_waiting_job_keeps_waiting() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![held()]), answer(Err("gh: HTTP 502"))])
        .unwrap();
    h.requests.clear();
    h.run(vec![prs(vec![held()])]).unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_failure_with_no_run_beside_a_held_one_cannot_be_rerun() {
    let mut pull = held();
    pull.checks_detail.push(Check {
        name: "ci/legacy".to_string(),
        conclusion: CheckConclusion::Failure,
        ..Check::default()
    });
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: a failing check cannot be rerun"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_newer_run_waiting_only_for_an_approval_does_not_hold_an_older_failure() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail[0].newer_run_running = true;
    pull.checks_detail.push(waiting_for_approval("deploy", 80));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

fn hold(check: &mut Check) {
    check.run_finished = false;
    check.run_held_by = Some("deploy".to_string());
}

fn held() -> PullRequest {
    let mut pull = failing_pr(&[70]);
    hold(&mut pull.checks_detail[0]);
    pull.checks_detail.push(waiting_for_approval("deploy", 70));
    pull
}

fn asked(run_id: u64) -> Request {
    Request::Approval(ApprovalTarget {
        repo: "acme/webapp".to_string(),
        run_id,
    })
}

fn answer(result: Result<bool, &str>) -> std::io::Result<Input> {
    Ok(Input::Approval(
        ApprovalTarget {
            repo: "acme/webapp".to_string(),
            run_id: 70,
        },
        result.map_err(|err| err.to_string().into()),
    ))
}
