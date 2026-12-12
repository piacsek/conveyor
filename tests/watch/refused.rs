use conveyor::app::{Input, StatusTarget};
use conveyor::model::health::EventKind;
use conveyor::model::prs::{MergeState, PullRequest};
use conveyor::sources::failure::Failure;

use crate::helpers::{
    enqueue, footer, left, queued, status_answer, still_watching, tall, watchable, watched,
};
use crate::support::{Harness, NOW, prs};

#[test]
fn a_refusal_naming_the_queue_in_parentheses_reads_as_already_queued() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("gh: Pull request could not be enqueued (it is already in the merge queue)"),
        ),
    ])
    .unwrap();

    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn an_unclosed_parenthesis_keeps_the_rest_of_the_refusal() {
    let mut h = tall();
    watched(&mut h, queued());

    h.run(vec![
        prs(vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(
            enqueue(),
            Err("gh: Could not enqueue (merge queue: pull request is already queued"),
        ),
    ])
    .unwrap();

    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(
        footer(&h).starts_with("#4821 is in the merge queue already"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_refused_enqueue_of_a_behind_pull_request_says_so_before_github_s_words() {
    let mut h = watching_behind();

    h.run(vec![failed_with(Failure::said_by_gh(
        "gh: A conversation must be resolved".to_string(),
    ))])
    .unwrap();

    assert!(
        footer(&h).starts_with(
            "stopped watching #4821: it could not be added to the merge queue: A conversation must be resolved "
        ),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_refusal_of_several_lines_shows_only_its_first() {
    let mut h = watching_behind();

    h.run(vec![failed_with(Failure::said_by_gh(
        "gh: A conversation must be resolved\nCommits must be signed".to_string(),
    ))])
    .unwrap();

    assert!(
        footer(&h).starts_with(
            "stopped watching #4821: it could not be added to the merge queue: A conversation must be resolved "
        ),
        "{}",
        footer(&h)
    );
    assert!(!h.screen().contains("signed"), "{}", h.screen());
}

#[test]
fn the_captured_refusal_reads_without_gh_s_prefix() {
    let mut h = watching_behind();

    h.run(vec![failed_with(Failure::said_by_gh(
        include_str!("../fixtures/enqueue-refused-no-queue.txt")
            .trim()
            .to_string(),
    ))])
    .unwrap();

    assert!(
        footer(&h).starts_with(
            "stopped watching #4821: it could not be added to the merge queue: Merge queues are not enabled for piacsek/conveyor. "
        ),
        "{}",
        footer(&h)
    );
}

#[test]
fn an_enqueue_of_a_behind_pull_request_that_failed_offline_keeps_the_generic_line() {
    let mut h = watching_behind();

    h.run(vec![failed_with(Failure::said_by_gh(
        "error connecting to api.github.com".to_string(),
    ))])
    .unwrap();

    assert_eq!(footer_reason(&h), GENERIC);
}

#[test]
fn an_enqueue_of_a_behind_pull_request_that_crashed_keeps_the_generic_line() {
    let mut h = watching_behind();
    let payload: Box<dyn std::any::Any + Send> = Box::new("index out of bounds");

    h.run(vec![failed_with(Failure::crashed(payload.as_ref()))])
        .unwrap();

    assert_eq!(footer_reason(&h), GENERIC);
}

#[test]
fn an_enqueue_of_a_behind_pull_request_signed_out_keeps_the_generic_line() {
    let mut h = watching_behind();

    h.run(vec![failed_with(Failure::said_by_gh(
        "To get started with GitHub CLI, please run:  gh auth login".to_string(),
    ))])
    .unwrap();

    assert_eq!(footer_reason(&h), GENERIC);
}

#[test]
fn a_refused_enqueue_of_a_clean_pull_request_keeps_the_generic_line() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![prs(vec![clean_not_queued()])]).unwrap();

    h.run(vec![failed_with(Failure::said_by_gh(
        "gh: A conversation must be resolved".to_string(),
    ))])
    .unwrap();

    assert_eq!(footer_reason(&h), GENERIC);
}

const GENERIC: &str = "stopped watching #4821: it could not be added to the merge queue";

fn watching_behind() -> Harness {
    let mut behind = clean_not_queued();
    behind.merge_state = MergeState::Behind;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![prs(vec![behind])]).unwrap();
    h
}

fn clean_not_queued() -> PullRequest {
    let mut pull = queued();
    pull.queue_position = None;
    pull
}

fn failed_with(failure: Failure) -> std::io::Result<Input> {
    Ok(Input::StatusChanged(
        StatusTarget {
            number: 4821,
            repo: "acme/webapp".to_string(),
            title: "Retry hooks".to_string(),
            head_oid: "8c1f2a7d4821".to_string(),
            change: enqueue(),
        },
        Err(failure),
    ))
}

fn footer_reason(h: &Harness) -> String {
    footer(h).split("  ").next().unwrap_or_default().to_string()
}
