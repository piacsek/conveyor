mod support;

use std::time::{Duration, UNIX_EPOCH};

use conveyor::app::{Input, Request};
use conveyor::model::builds::{Build, BuildStatus};
use conveyor::model::deployed::Comparison;
use conveyor::model::history::UNKNOWN_COMMIT;
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;
use support::{
    Harness, NOW, behind_by, build, builds, compare_ask, compared, deployed, deployment, key,
    tick_at,
};

#[test]
fn a_sha_that_changes_while_its_compare_runs_waits_for_that_compare_to_land() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        deployed(vec![deployment("prod", 8, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![compared(7, 26, Ok(behind_by(50, 3 * 86_400)))])
        .unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[1], compare_ask(8, 26));
}

#[test]
fn a_sha_github_does_not_know_is_compared_again_once_the_oldest_loaded_build_changes() {
    let mut h = Harness::with_size(160, 20);
    let unknown = format!("{UNKNOWN_COMMIT} 00000000");
    let mut shifted = main_builds();
    shifted.insert(0, build(31, BuildStatus::Success, None));
    shifted.pop();

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err(&unknown)),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![builds(shifted)]).unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[1], compare_ask(7, 27));
}

#[test]
fn a_repository_github_cannot_resolve_is_not_compared_again() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(
            7,
            26,
            Err("GraphQL: Could not resolve to a Repository with the name 'acme/webapp'."),
        ),
        deployed(vec![deployment("prod", 7, None)]),
        tick_at(NOW + 3600),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn r_on_deployed_compares_a_sha_github_did_not_know_again() {
    let mut h = Harness::with_size(160, 20);
    let unknown = format!("{UNKNOWN_COMMIT} 00000000");

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err(&unknown)),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn capital_r_anywhere_compares_a_sha_that_keeps_failing_again_at_once() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 2);

    h.run(vec![key(KeyCode::Char('R'))]).unwrap();

    assert_eq!(compares(&h).len(), 3);
}

#[test]
fn a_compare_that_fails_again_waits_a_minute_before_it_is_asked_again() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        tick_at(NOW + 30),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 2);

    h.run(vec![
        tick_at(NOW + 61),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 3);
}

#[test]
fn a_compare_that_keeps_failing_waits_twice_as_long_each_time() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        tick_at(NOW + 61),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh did not answer within 30s")),
        tick_at(NOW + 61 + 119),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 3);

    h.run(vec![
        tick_at(NOW + 61 + 121),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 4);
}

#[test]
fn a_compare_that_answers_starts_the_wait_over() {
    let mut h = Harness::with_size(160, 20);
    let mut shifted = main_builds();
    shifted.insert(0, build(31, BuildStatus::Success, None));
    shifted.pop();

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("gh: HTTP 502")),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
        builds(shifted),
        compared(7, 27, Err("gh: HTTP 502")),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 4);
}

#[test]
fn a_rate_limited_compare_waits_until_github_says_the_limit_resets() {
    let mut h = Harness::with_size(160, 20);
    let limited = Failure::said_by_gh("GraphQL: API rate limit exceeded".to_string())
        .resetting_at(UNIX_EPOCH + Duration::from_secs(NOW + 600));

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        Ok(Input::Compared(compare_ask(7, 26), Err(limited))),
        tick_at(NOW + 120),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![tick_at(NOW + 600)]).unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn a_rate_limited_compare_is_asked_again_when_the_pause_ends_without_a_refresh() {
    let mut h = Harness::with_size(160, 20);
    let limited = Failure::said_by_gh("gh: API rate limit exceeded (HTTP 403)".to_string());

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        Ok(Input::Compared(compare_ask(7, 26), Err(limited))),
        tick_at(NOW + 59),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![tick_at(NOW + 60)]).unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn a_rate_limit_whose_reset_has_already_passed_still_pauses_a_minute() {
    let mut h = Harness::with_size(160, 20);
    let limited = Failure::said_by_gh("GraphQL: API rate limit exceeded".to_string())
        .resetting_at(UNIX_EPOCH + Duration::from_secs(NOW - 5));

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        Ok(Input::Compared(compare_ask(7, 26), Err(limited))),
        tick_at(NOW + 59),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![tick_at(NOW + 60)]).unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn a_sha_too_far_behind_is_not_compared_again_when_the_oldest_loaded_build_moves() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(Comparison::TooFar)),
        builds(shifted()),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn a_sha_off_the_branch_is_not_compared_again_when_the_oldest_loaded_build_moves() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("preview", 7, None)]),
        compared(7, 26, Ok(Comparison::OffBranch)),
        builds(shifted()),
        deployed(vec![deployment("preview", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn r_on_deployed_compares_a_sha_too_far_behind_again() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(Comparison::TooFar)),
        builds(shifted()),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[1], compare_ask(7, 27));
}

fn shifted() -> Vec<Build> {
    let mut shifted = main_builds();
    shifted.insert(0, build(31, BuildStatus::Success, None));
    shifted.pop();
    shifted
}

fn main_builds() -> Vec<Build> {
    (26..=30)
        .rev()
        .map(|run| build(run, BuildStatus::Success, None))
        .collect()
}

fn compares(h: &Harness) -> Vec<conveyor::app::CompareAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Compare(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}
