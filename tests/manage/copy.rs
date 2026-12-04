use std::io;

use conveyor::app::Input;
use conveyor::model::builds::{Build, BuildStatus};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::tall;
use crate::support::{behind_by, build, builds, compared, deployed, deployment, key};

#[test]
fn c_copies_the_merges_the_environment_is_missing_as_markdown() {
    let mut h = tall();

    h.run(on_deployed(seed(28), vec![key(KeyCode::Char('c'))]))
        .unwrap();

    assert_eq!(
        h.opener.copied(),
        vec![
            "uat is 3 merges behind main (2h):\n\
             - [#412 Add a retry to the export job](https://github.com/acme/webapp/pull/412) (alice)\n\
             - Bump the image base (8c1f2a7d)\n\
             - [#409 Fix the date picker on Safari](https://github.com/acme/webapp/pull/409) (bob)\n"
                .to_string()
        ]
    );
}

#[test]
fn the_footer_confirms_how_many_merges_were_copied() {
    let mut h = tall();

    h.run(on_deployed(seed(28), vec![key(KeyCode::Char('c'))]))
        .unwrap();

    assert!(
        h.screen().contains("copied 3 merges uat is missing"),
        "{}",
        h.screen()
    );
}

#[test]
fn one_missing_merge_reads_singular() {
    let mut h = tall();

    h.run(on_deployed(PUSH.to_string(), vec![key(KeyCode::Char('c'))]))
        .unwrap();

    assert!(
        h.screen().contains("copied 1 merge uat is missing"),
        "{}",
        h.screen()
    );
    assert!(
        h.opener.copied()[0].starts_with("uat is 1 merge behind main (2h):\n"),
        "{:?}",
        h.opener.copied()
    );
}

#[test]
fn an_environment_at_main_has_nothing_to_copy() {
    let mut h = tall();

    h.run(on_deployed(seed(31), vec![key(KeyCode::Char('c'))]))
        .unwrap();

    assert!(
        h.screen()
            .contains("c  copy missing · uat is at main, nothing to copy"),
        "{}",
        h.screen()
    );
    assert!(h.opener.copied().is_empty(), "{:?}", h.opener.copied());
}

#[test]
fn an_environment_older_than_the_loaded_builds_has_nothing_to_copy() {
    let mut h = tall();

    h.run(on_deployed(seed(7), vec![key(KeyCode::Char('c'))]))
        .unwrap();

    assert!(
        h.screen()
            .contains("c  copy missing · uat's build is not in Main builds"),
        "{}",
        h.screen()
    );
    assert!(h.opener.copied().is_empty(), "{:?}", h.opener.copied());
}

#[test]
fn an_environment_github_counts_behind_main_says_its_build_is_older_than_the_loaded_ones() {
    let mut h = tall();
    let mut inputs = on_main(main_builds(), seed(7));
    inputs.insert(
        inputs.len() - 1,
        compared(7, 28, Ok(behind_by(50, 3 * 86_400))),
    );
    inputs.push(key(KeyCode::Char('c')));

    h.run(inputs).unwrap();

    assert!(
        h.screen()
            .contains("c  copy missing · uat is older than the last 5 builds"),
        "{}",
        h.screen()
    );
    assert!(h.opener.copied().is_empty(), "{:?}", h.opener.copied());
}

#[test]
fn before_main_builds_has_loaded_the_offer_says_it_is_still_loading() {
    let mut h = tall();

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![deployment("uat", 28, None)]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('c')),
    ])
    .unwrap();

    assert!(
        h.screen()
            .contains("c  copy missing · Main builds is still loading"),
        "{}",
        h.screen()
    );
    assert!(h.opener.copied().is_empty(), "{:?}", h.opener.copied());
}

#[test]
fn a_build_that_names_its_pull_request_only_in_its_title_links_it_once_with_its_actor() {
    let mut h = tall();
    let mut squashed = build(29, BuildStatus::Success, None);
    squashed.title = "Fix the date picker on Safari (#409)".to_string();
    squashed.pr_number = Some(409);

    h.run(on_builds(
        vec![squashed, build(28, BuildStatus::Success, None)],
        seed(28),
    ))
    .unwrap();

    assert_eq!(
        h.opener.copied(),
        vec![
            "uat is 1 merge behind main (2h):\n\
             - [#409 Fix the date picker on Safari](https://github.com/acme/webapp/pull/409) (bot)\n"
                .to_string()
        ]
    );
}

#[test]
fn a_missing_build_with_no_creation_time_leaves_the_age_out() {
    let mut h = tall();
    let mut undated = build(29, BuildStatus::Success, None);
    undated.created_at = None;

    h.run(on_builds(
        vec![undated, build(28, BuildStatus::Success, None)],
        seed(28),
    ))
    .unwrap();

    assert!(
        h.opener.copied()[0].starts_with("uat is 1 merge behind main:\n"),
        "{:?}",
        h.opener.copied()
    );
}

const PUSH: &str = "8c1f2a7d9e0b3c4d5e6f7a8b9c0d1e2f3a4b5c6d";

fn seed(run_number: u64) -> String {
    format!("{run_number:040x}")
}

fn on_deployed(sha: String, then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = on_main(main_builds(), sha);
    inputs.extend(then);
    inputs
}

fn on_builds(main: Vec<Build>, sha: String) -> Vec<io::Result<Input>> {
    let mut inputs = on_main(main, sha);
    inputs.push(key(KeyCode::Char('c')));
    inputs
}

fn on_main(main: Vec<Build>, sha: String) -> Vec<io::Result<Input>> {
    let mut uat = deployment("uat", 0, None);
    uat.sha = Some(sha);
    vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        builds(main),
        deployed(vec![uat]),
        key(KeyCode::Char('S')),
    ]
}

fn main_builds() -> Vec<Build> {
    let mut rerun = build(
        32,
        BuildStatus::Success,
        Some((412, "alice", "Add a retry to the export job")),
    );
    rerun.sha = seed(31);
    let mut push = build(30, BuildStatus::Success, None);
    push.title = "Bump the image base".to_string();
    push.sha = PUSH.to_string();
    vec![
        rerun,
        build(
            31,
            BuildStatus::Success,
            Some((412, "alice", "Add a retry to the export job")),
        ),
        push,
        build(
            29,
            BuildStatus::Success,
            Some((409, "bob", "Fix the date picker on Safari")),
        ),
        build(28, BuildStatus::Success, None),
    ]
}
