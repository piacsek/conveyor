use conveyor::app::{Input, Request};
use conveyor::model::prs::{PullRequest, StatusChange};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Modifier;

use crate::helpers::{draft, open, status, status_changed, tall};
use crate::support::{key, merge_target, prs};

#[test]
fn s_with_several_selected_opens_a_menu_for_all_of_them() {
    let mut h = tall();

    h.run(selected(three_open(), 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("Manage 3 pull requests"), "{screen}");
}

#[test]
fn the_batch_menu_counts_the_pull_requests_each_action_applies_to() {
    let mut h = tall();
    let pulls = vec![
        open(1, "Add billing export"),
        draft(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ];

    h.run(selected(pulls, 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    let screen = h.screen();
    assert!(
        offer_line(&screen, "m  merge").ends_with("2 of 3"),
        "{screen}"
    );
    assert!(
        offer_line(&screen, "t  mark ready").ends_with("1 of 3"),
        "{screen}"
    );
    assert!(
        offer_line(&screen, "v  approve").ends_with("3 of 3"),
        "{screen}"
    );
    assert!(
        offer_line(&screen, "x  close PRs").ends_with("3 of 3"),
        "{screen}"
    );
}

#[test]
fn the_batch_menu_leaves_out_the_single_pull_request_actions() {
    let mut h = tall();

    h.run(selected(three_open(), 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    let screen = h.screen();
    assert!(!screen.contains("c  check out"), "{screen}");
    assert!(!screen.contains("w  watch"), "{screen}");
    assert!(!screen.contains("e  leave"), "{screen}");
}

#[test]
fn an_action_no_selected_pull_request_takes_is_dim() {
    let mut h = tall();

    h.run(selected(three_open(), 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    let screen = h.screen();
    let (x, y) = position(&screen, "t  mark ready");
    assert!(h.cell(x, y).modifier.contains(Modifier::DIM), "{screen}");
}

#[test]
fn s_with_one_selected_opens_the_single_pull_request_menu() {
    let mut h = tall();

    h.run(vec![
        prs(three_open()),
        key(KeyCode::Char('G')),
        key(KeyCode::Char('J')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Manage #3"), "{screen}");
}

#[test]
fn picking_an_action_sends_one_write_per_pull_request_it_applies_to() {
    let mut h = tall();
    let pulls = vec![
        open(1, "Add billing export"),
        draft(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ];
    h.run(selected(pulls, 2)).unwrap();

    h.run(pick('m')).unwrap();

    assert_eq!(
        h.requests,
        vec![
            Request::Merge(merge_target(1, "Add billing export")),
            Request::Merge(merge_target(3, "Bump tokio")),
        ]
    );
}

#[test]
fn each_card_shows_its_own_progress() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();

    h.run(pick('v')).unwrap();

    let screen = h.screen();
    assert_eq!(screen.matches("approving…").count(), 3, "{screen}");
}

#[test]
fn once_every_write_finished_one_notice_sums_up_the_batch() {
    let mut h = tall();
    let pulls = vec![
        open(1, "Add billing export"),
        draft(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ];
    h.run(selected(pulls, 2)).unwrap();
    h.run(pick('m')).unwrap();

    h.run(vec![merged(1, Ok(())), merged(3, Ok(()))]).unwrap();

    assert_eq!(
        h.app.notice.as_deref(),
        Some("merge: 2 done, 1 skipped (#2 is a draft)")
    );
}

#[test]
fn the_selection_clears_once_the_batch_finished() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();
    h.run(pick('m')).unwrap();

    h.run(vec![
        merged(1, Ok(())),
        merged(2, Ok(())),
        merged(3, Ok(())),
    ])
    .unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn a_pull_request_with_a_write_in_flight_is_skipped() {
    let mut h = tall();
    h.run(vec![
        prs(three_open()),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('v')),
        key(KeyCode::Char('y')),
        key(KeyCode::Char('J')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();
    h.requests.clear();

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('x')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert_eq!(
        h.requests,
        vec![
            status(2, "Retry webhook sends", StatusChange::Close),
            status(3, "Bump tokio", StatusChange::Close),
        ]
    );
}

#[test]
fn close_asks_first_with_the_count() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();

    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('x'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("close 3 PRs? y/n"), "{screen}");
    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn any_key_but_y_closes_nothing() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('x')),
        key(KeyCode::Char('n')),
    ])
    .unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert_eq!(h.app.notice.as_deref(), Some("nothing changed"));
}

#[test]
fn a_failed_write_counts_as_failed_in_the_notice() {
    let mut h = tall();
    h.run(selected(three_open(), 1)).unwrap();
    h.run(pick('v')).unwrap();

    h.run(vec![
        status_changed(1, approve(1), Ok(())),
        status_changed(2, approve(2), Err("HTTP 422")),
    ])
    .unwrap();

    assert_eq!(h.app.notice.as_deref(), Some("approve: 1 done, 1 failed"));
}

#[test]
fn picking_an_action_no_pull_request_takes_sends_nothing_and_says_why() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();

    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('t'))])
        .unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert_eq!(
        h.app.notice.as_deref(),
        Some("mark ready: 0 done, 3 skipped (#1 is not a draft)")
    );
}

#[test]
fn enable_auto_merge_skips_a_pull_request_that_already_merges_automatically() {
    let mut h = tall();
    let mut on = open(1, "Add billing export");
    on.can_disable_auto_merge = true;
    let mut off = open(2, "Retry webhook sends");
    off.can_enable_auto_merge = true;
    h.run(selected(vec![on, off], 1)).unwrap();

    h.run(pick('a')).unwrap();
    h.run(vec![status_changed(2, auto_merge(2), Ok(()))])
        .unwrap();

    assert_eq!(
        h.app.notice.as_deref(),
        Some("enable auto-merge: 1 done, 1 skipped (#1 merges automatically already)")
    );
}

#[test]
fn every_batch_action_asks_first_with_the_count_it_applies_to() {
    let mut h = tall();
    let pulls = vec![
        open(1, "Add billing export"),
        draft(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ];
    h.run(selected(pulls, 2)).unwrap();

    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('m'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("merge 2 PRs? y/n"), "{screen}");
    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn any_key_but_y_merges_nothing() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('m')),
        key(KeyCode::Char('n')),
    ])
    .unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert_eq!(h.app.notice.as_deref(), Some("nothing changed"));
}

#[test]
fn s_while_a_batch_runs_opens_nothing_and_says_so() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();
    h.run(pick('m')).unwrap();

    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    assert_eq!(h.app.notice.as_deref(), Some("a batch is still running"));
    assert_eq!(h.app.mode, conveyor::app::Mode::Normal);
}

#[test]
fn the_first_batch_still_sums_up_after_s_was_refused() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();
    h.run(pick('m')).unwrap();
    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('v'))])
        .unwrap();

    h.run(vec![
        merged(1, Ok(())),
        merged(2, Ok(())),
        merged(3, Ok(())),
    ])
    .unwrap();

    assert_eq!(h.app.notice.as_deref(), Some("merge: 3 done"));
}

#[test]
fn a_range_selected_while_the_batch_ran_survives_its_end() {
    let mut h = tall();
    h.run(selected(three_open(), 1)).unwrap();
    h.run(pick('m')).unwrap();
    h.run(vec![key(KeyCode::Char('j')), key(KeyCode::Char('K'))])
        .unwrap();

    h.run(vec![merged(1, Ok(())), merged(2, Ok(()))]).unwrap();

    assert_eq!(h.app.selected_pulls().len(), 2);
}

#[test]
fn a_failure_dismissed_before_the_batch_ends_still_counts_as_failed() {
    let mut h = tall();
    h.run(selected(three_open(), 1)).unwrap();
    h.run(pick('v')).unwrap();
    h.run(vec![status_changed(2, approve(2), Err("HTTP 422"))])
        .unwrap();

    h.run(vec![key(KeyCode::Esc), key(KeyCode::Esc)]).unwrap();
    h.run(vec![status_changed(1, approve(1), Ok(()))]).unwrap();

    assert_eq!(h.app.notice.as_deref(), Some("approve: 1 done, 1 failed"));
}

#[test]
fn y_sends_only_what_the_question_counted_and_skips_what_changed_since() {
    let mut h = tall();
    let pulls = vec![
        open(1, "Add billing export"),
        draft(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ];
    h.run(selected(pulls, 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('m'))])
        .unwrap();
    let mut moved = open(3, "Bump tokio");
    moved.head_oid = "4b9e01c3".to_string();
    h.run(vec![prs(vec![
        open(1, "Add billing export"),
        open(2, "Retry webhook sends"),
        moved,
    ])])
    .unwrap();

    h.requests.clear();

    h.run(vec![key(KeyCode::Char('y'))]).unwrap();

    assert_eq!(
        h.requests,
        vec![Request::Merge(merge_target(1, "Add billing export"))]
    );
}

#[test]
fn what_changed_between_the_question_and_y_reads_as_changed() {
    let mut h = tall();
    h.run(selected(three_open(), 2)).unwrap();
    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('m'))])
        .unwrap();
    let mut moved = open(2, "Retry webhook sends");
    moved.head_oid = "4b9e01c3".to_string();
    h.run(vec![prs(vec![
        open(1, "Add billing export"),
        moved,
        open(3, "Bump tokio"),
    ])])
    .unwrap();

    h.run(vec![key(KeyCode::Char('y'))]).unwrap();
    h.run(vec![merged(1, Ok(())), merged(3, Ok(()))]).unwrap();

    assert_eq!(
        h.app.notice.as_deref(),
        Some("merge: 2 done, 1 skipped (#2 changed)")
    );
}

#[test]
fn a_write_that_timed_out_counts_as_unsure_not_failed() {
    let mut h = tall();
    h.run(selected(three_open(), 1)).unwrap();
    h.run(pick('m')).unwrap();

    h.run(vec![
        merged(1, Ok(())),
        Ok(Input::Merged(
            merge_target(2, ""),
            Err(Failure::unanswered("may be merged", 60)),
        )),
    ])
    .unwrap();

    assert_eq!(h.app.notice.as_deref(), Some("merge: 1 done, 1 unsure"));
}

fn three_open() -> Vec<PullRequest> {
    vec![
        open(1, "Add billing export"),
        open(2, "Retry webhook sends"),
        open(3, "Bump tokio"),
    ]
}

fn selected(pulls: Vec<PullRequest>, extra: usize) -> Vec<std::io::Result<Input>> {
    let mut inputs = vec![prs(pulls)];
    inputs.extend((0..extra).map(|_| key(KeyCode::Char('J'))));
    inputs
}

fn merged(number: u64, result: Result<(), &str>) -> std::io::Result<Input> {
    Ok(Input::Merged(
        merge_target(number, ""),
        result.map_err(|err| err.to_string().into()),
    ))
}

fn approve(number: u64) -> StatusChange {
    StatusChange::Approve {
        node_id: format!("PR_node{number}"),
        head_oid: format!("8c1f2a7d{number}"),
    }
}

fn offer_line(screen: &str, needle: &str) -> String {
    let line = screen
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle} is not on screen: {screen}"));
    let from = line.find(needle).unwrap_or_default();
    line[from..]
        .split('│')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_string()
}

fn position(screen: &str, needle: &str) -> (u16, u16) {
    screen
        .lines()
        .enumerate()
        .find_map(|(y, line)| {
            line.find(needle)
                .map(|at| (cell(line[..at].chars().count()), cell(y)))
        })
        .unwrap_or_else(|| panic!("{needle} is not on screen: {screen}"))
}

fn auto_merge(number: u64) -> StatusChange {
    StatusChange::EnableAutoMerge {
        node_id: format!("PR_node{number}"),
        method: conveyor::config::MergeMethod::Squash,
        head_oid: format!("8c1f2a7d{number}"),
    }
}

fn cell(at: usize) -> u16 {
    u16::try_from(at).unwrap_or(u16::MAX)
}

fn pick(letter: char) -> Vec<std::io::Result<Input>> {
    vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char(letter)),
        key(KeyCode::Char('y')),
    ]
}
