use ratatui::crossterm::event::KeyCode;

use conveyor::text::cells;

use crate::support::{Harness, NOW, key, pr, prs, prs_in, status_target, tick_at};

const LONG_REASON: &str = "Pull request #4821 cannot be marked ready for review because the \
    repository requires every commit to be signed and the head commit 8c1f2a7d of retry-hooks \
    carries no signature that GitHub could verify against the key of its author";

#[test]
fn d_toggles_a_details_pane_with_failed_checks_first() {
    use conveyor::model::prs::{Check, CheckConclusion, MergeState, ReviewDecision};
    let mut h = Harness::with_size(160, 24);
    let mut detailed = pr(4821, "Retry hooks");
    detailed.head_ref = "webhook-retry".to_string();
    detailed.additions = 12;
    detailed.deletions = 3;
    detailed.review = ReviewDecision::Approved;
    detailed.merge_state = MergeState::Blocked;
    detailed.checks_detail = vec![
        Check {
            name: "lint".to_string(),
            conclusion: CheckConclusion::Success,
            url: "https://ci/lint".to_string(),
            ..Default::default()
        },
        Check {
            name: "api / test".to_string(),
            conclusion: CheckConclusion::Failure,
            url: "https://ci/test".to_string(),
            ..Default::default()
        },
    ];

    h.run(vec![prs(vec![detailed]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("#4821 acme/webapp  webhook-retry  +12 −3"),
        "{screen}"
    );
    assert!(screen.contains("review: approved"), "{screen}");
    assert!(screen.contains("merge: blocked"), "{screen}");
    let test_line = screen
        .lines()
        .position(|l| l.contains("✗ api / test"))
        .unwrap();
    let lint_line = screen.lines().position(|l| l.contains("✓ lint")).unwrap();
    assert!(test_line < lint_line, "failures first: {screen}");
    assert!(!screen.contains("https://"), "no check URLs: {screen}");

    h.run(vec![key(KeyCode::Char('d'))]).unwrap();
    assert!(!h.screen().contains("review: approved"), "{}", h.screen());
    assert!(!h.screen().contains("✓ lint"), "{}", h.screen());
}

#[test]
fn a_skipped_check_keeps_the_dash_that_never_meant_cancelled() {
    use conveyor::model::prs::{Check, CheckConclusion};
    let mut h = Harness::with_size(160, 20);
    let mut skipping = pr(4821, "Retry hooks");
    skipping.checks_detail = vec![Check {
        name: "e2e".to_string(),
        conclusion: CheckConclusion::Skipped,
        url: String::new(),
        ..Default::default()
    }];

    h.run(vec![prs(vec![skipping]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("- e2e"), "{screen}");
    assert!(!screen.contains("⊘"), "⊘ is only ever cancelled: {screen}");
}

#[test]
fn each_check_in_the_details_says_how_long_it_took_or_has_been_running() {
    use conveyor::model::prs::{Check, CheckConclusion};
    use std::time::{Duration, UNIX_EPOCH};
    let at = |secs: u64| Some(UNIX_EPOCH + Duration::from_secs(secs));
    let mut h = Harness::with_size(160, 20);
    let mut checked = pr(4821, "Retry hooks");
    checked.checks_detail = vec![
        Check {
            name: "lint".to_string(),
            conclusion: CheckConclusion::Success,
            started_at: at(NOW - 300),
            completed_at: at(NOW - 258),
            ..Default::default()
        },
        Check {
            name: "api / test".to_string(),
            conclusion: CheckConclusion::Pending,
            started_at: at(NOW - 192),
            ..Default::default()
        },
        Check {
            name: "ci/circleci".to_string(),
            conclusion: CheckConclusion::Pending,
            ..Default::default()
        },
    ];

    h.run(vec![
        prs(vec![checked]),
        tick_at(NOW),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("✓ lint  42s"), "{screen}");
    assert!(screen.contains(" api / test  3m12s"), "{screen}");
    let after_status = screen.split("ci/circleci").nth(1).unwrap_or_default();
    let rest_of_line = after_status.split('│').next().unwrap_or_default();
    assert_eq!(rest_of_line.trim(), "", "{screen}");
}

#[test]
fn the_details_of_a_marked_card_start_with_the_whole_reason_and_its_time() {
    let mut h = Harness::with_size(160, 24);

    h.run(vec![
        prs(vec![draft(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
        tick_at(NOW + 3723),
        status_changed(Err(LONG_REASON)),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    let first = pane_line(&screen, 0);
    assert!(
        first.starts_with("│mark ready failed at 09:02:03: Pull request #4821"),
        "{screen}"
    );
    assert!(pane_line(&screen, 1).contains("of its author"), "{screen}");
    assert!(
        pane_line(&screen, 2).contains("#4821 acme/webapp"),
        "{screen}"
    );
    let y = cells(pane_top(&screen)) + 1;
    assert_eq!(h.cell(1, y).fg, ratatui::style::Color::Red);
}

#[test]
fn the_details_of_an_unmarked_card_start_as_before() {
    let mut h = Harness::with_size(160, 24);

    h.run(vec![
        prs(vec![draft(4821, "Retry hooks")]),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    assert!(
        pane_line(&h.screen(), 0).contains("#4821 acme/webapp"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_stacked_pull_request_names_its_base_and_the_pull_request_it_sits_on() {
    let mut h = Harness::with_size(160, 24);

    h.run(vec![prs(stacked_pair()), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: retry-backoff-part-1  ← #4820 Retry webhooks with backoff, part 1",
        "{screen}"
    );
    assert!(!screen.contains('⎇'), "{screen}");
}

#[test]
fn under_nerd_icons_the_base_line_carries_the_branch_and_pull_request_octicons() {
    let mut h = Harness::with_size(160, 24);
    h.app.config.ui.icons = conveyor::config::Icons::Nerd;

    h.run(vec![prs(stacked_pair()), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│\u{f418} base: retry-backoff-part-1  ← \u{f407} #4820 Retry webhooks with backoff, part 1",
        "{screen}"
    );
}

#[test]
fn a_pull_request_into_main_shows_its_base_branch_alone() {
    let mut h = Harness::with_size(160, 24);
    let mut into_main = pr(4821, "Retry hooks");
    into_main.base_ref = "main".to_string();

    h.run(vec![prs(vec![into_main]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: main",
        "{screen}"
    );
}

#[test]
fn a_branch_of_the_same_name_in_another_repository_is_not_the_parent() {
    let mut h = Harness::with_size(160, 24);
    let mut pair = stacked_pair();
    pair[1].repo = "acme/auth".to_string();

    h.run(vec![prs(pair), key(KeyCode::Char('d'))]).unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: retry-backoff-part-1",
        "{screen}"
    );
}

#[test]
fn a_pull_request_from_a_fork_is_not_the_parent() {
    let mut h = Harness::with_size(160, 24);
    let mut pair = stacked_pair();
    pair[1].cross_repository = true;

    h.run(vec![prs(pair), key(KeyCode::Char('d'))]).unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: retry-backoff-part-1",
        "{screen}"
    );
}

#[test]
fn a_pull_request_whose_head_is_its_own_base_does_not_point_at_itself() {
    let mut h = Harness::with_size(160, 24);
    let mut own = pr(4821, "Sync main into main");
    own.head_ref = "main".to_string();
    own.base_ref = "main".to_string();

    h.run(vec![prs(vec![own]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: main",
        "{screen}"
    );
}

#[test]
fn a_merged_pull_request_on_the_base_branch_is_not_the_parent() {
    let mut h = Harness::with_size(160, 24);
    let mut pair = stacked_pair();
    pair[1].state = conveyor::model::prs::PrState::Merged;

    h.run(vec![prs(pair), key(KeyCode::Char('d'))]).unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: retry-backoff-part-1",
        "{screen}"
    );
}

#[test]
fn the_parent_is_found_in_another_loaded_tab() {
    let mut config = conveyor::config::Config::default();
    config.prs.tab = vec![tab("mine"), tab("review")];
    let mut h = Harness::with_config(160, 24, config);
    let mut pair = stacked_pair();
    let parent = pair.pop().unwrap();
    let child = pair.pop().unwrap();

    h.run(vec![
        prs_in(0, vec![child]),
        prs_in(1, vec![parent]),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 1).trim_end_matches(['│', ' ']),
        "│base: retry-backoff-part-1  ← #4820 Retry webhooks with backoff, part 1",
        "{screen}"
    );
}

#[test]
fn the_parent_title_is_cut_to_fit_the_pane() {
    let mut h = Harness::with_size(60, 24);

    h.run(vec![prs(stacked_pair()), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    let line = pane_line(&screen, 1);
    assert!(line.contains("← #4820 Retry"), "{screen}");
    assert!(line.contains("…│"), "{screen}");
}

#[test]
fn the_review_line_names_who_approved() {
    let mut h = Harness::with_size(160, 24);

    h.run(vec![
        prs(vec![approved_by(&["alice", "bob"])]),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved by alice, bob  merge: clean",
        "{screen}"
    );
}

#[test]
fn under_nerd_icons_each_approver_carries_the_check_octicon() {
    let mut h = Harness::with_size(160, 24);
    h.app.config.ui.icons = conveyor::config::Icons::Nerd;

    h.run(vec![
        prs(vec![approved_by(&["alice", "bob"])]),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved by \u{f42e} alice, \u{f42e} bob  merge: clean",
        "{screen}"
    );
}

#[test]
fn approvers_that_do_not_fit_the_pane_become_a_count_before_the_merge_state() {
    let mut h = Harness::with_size(160, 24);
    let many = approved_by(&[
        "alice-of-the-platform-team",
        "bob-of-the-platform-team",
        "carol-of-the-platform-team",
        "dave-of-the-platform-team",
        "erin-of-the-platform-team",
        "frank-of-the-platform-team",
    ]);

    h.run(vec![prs(vec![many]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved by alice-of-the-platform-team, bob-of-the-platform-team, carol-of-the-platform-team, dave-of-the-platform-team +2  merge: clean",
        "{screen}"
    );
}

#[test]
fn an_approver_too_long_for_the_pane_leaves_only_the_count() {
    let mut h = Harness::with_size(160, 24);
    let long = "a".repeat(200);

    h.run(vec![
        prs(vec![approved_by(&[&long])]),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved +1  merge: clean",
        "{screen}"
    );
}

#[test]
fn approvers_are_named_where_no_review_is_required() {
    use conveyor::model::prs::ReviewDecision;
    let mut h = Harness::with_size(160, 24);
    let mut optional = approved_by(&["alice"]);
    optional.review = ReviewDecision::None;

    h.run(vec![prs(vec![optional]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved by alice  merge: clean",
        "{screen}"
    );
}

#[test]
fn where_no_review_is_required_a_pull_request_nobody_approved_keeps_its_dash() {
    use conveyor::model::prs::ReviewDecision;
    let mut h = Harness::with_size(160, 24);
    let mut unreviewed = approved_by(&[]);
    unreviewed.review = ReviewDecision::None;

    h.run(vec![prs(vec![unreviewed]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: —  merge: clean",
        "{screen}"
    );
}

#[test]
fn where_no_review_is_required_a_request_for_changes_hides_the_approvers() {
    use conveyor::model::prs::ReviewDecision;
    let mut h = Harness::with_size(160, 24);
    let mut disputed = approved_by(&["alice"]);
    disputed.review = ReviewDecision::None;
    disputed.changes_requested = true;

    h.run(vec![prs(vec![disputed]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: —  merge: clean",
        "{screen}"
    );
}

#[test]
fn a_pull_request_nobody_approved_keeps_its_review_line() {
    let mut h = Harness::with_size(160, 24);

    h.run(vec![prs(vec![approved_by(&[])]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: approved  merge: clean",
        "{screen}"
    );
}

#[test]
fn approvers_are_named_only_once_the_pull_request_is_approved() {
    use conveyor::model::prs::ReviewDecision;
    let mut h = Harness::with_size(160, 24);
    let mut pending = approved_by(&["alice"]);
    pending.review = ReviewDecision::ReviewRequired;

    h.run(vec![prs(vec![pending]), key(KeyCode::Char('d'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        pane_line(&screen, 2).trim_end_matches(['│', ' ']),
        "│review: review required  merge: clean",
        "{screen}"
    );
}

fn approved_by(logins: &[&str]) -> conveyor::model::prs::PullRequest {
    use conveyor::model::prs::{MergeState, ReviewDecision};
    let mut approved = pr(4821, "Retry hooks");
    approved.review = ReviewDecision::Approved;
    approved.merge_state = MergeState::Clean;
    approved.approvers = logins.iter().map(|login| login.to_string()).collect();
    approved
}

fn draft(number: u64, title: &str) -> conveyor::model::prs::PullRequest {
    let mut pull = pr(number, title);
    pull.is_draft = true;
    pull
}

fn status_changed(result: Result<(), &str>) -> std::io::Result<conveyor::app::Input> {
    Ok(conveyor::app::Input::StatusChanged(
        status_target(4821, "", conveyor::model::prs::StatusChange::Ready),
        result.map_err(|err| err.to_string().into()),
    ))
}

fn stacked_pair() -> Vec<conveyor::model::prs::PullRequest> {
    let mut child = pr(4821, "Retry webhooks with backoff, part 2");
    child.head_ref = "retry-backoff-part-2".to_string();
    child.base_ref = "retry-backoff-part-1".to_string();
    let mut parent = pr(4820, "Retry webhooks with backoff, part 1");
    parent.head_ref = "retry-backoff-part-1".to_string();
    parent.base_ref = "main".to_string();
    vec![child, parent]
}

fn tab(name: &str) -> conveyor::config::PrsTab {
    conveyor::config::PrsTab {
        name: name.to_string(),
        query: format!("is:pr {name}"),
        limit: None,
    }
}

fn pane_top(screen: &str) -> usize {
    screen
        .lines()
        .position(|line| line.starts_with("┌#4821"))
        .unwrap_or_else(|| panic!("no details pane: {screen}"))
}

fn pane_line(screen: &str, index: usize) -> String {
    let top = pane_top(screen);
    screen
        .lines()
        .nth(top + 1 + index)
        .unwrap_or_default()
        .to_string()
}
