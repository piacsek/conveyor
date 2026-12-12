use conveyor::app::Input;
use conveyor::model::prs::{Check, CheckConclusion, StatusChange};
use conveyor::text::cells;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use crate::helpers::{nerd, three};
use crate::support::{Harness, entry, key, pr, prs, queue, status_target};

#[test]
fn no_pull_requests_shows_an_empty_column_and_q_quits() {
    let mut h = Harness::new();

    h.run(vec![prs(vec![]), key(KeyCode::Char('q'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("My PRs (0)"), "{screen}");
    assert!(screen.contains("no open pull requests"), "{screen}");
    assert!(h.opener.opened().is_empty());
}

#[test]
fn the_column_says_fetching_until_the_first_data_arrives() {
    let mut h = Harness::new();

    h.run(vec![key(KeyCode::Char('q'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("fetching…"), "{screen}");
    assert!(!screen.contains("no open pull requests"), "{screen}");
}

#[test]
fn cards_stack_a_title_a_dim_meta_line_and_the_unhappy_checks_under_a_selection_bar() {
    let mut h = Harness::new();
    let mut first = pr(4821, "Retry hooks");
    first.head_ref = "webhook-retry".to_string();
    first.additions = 12;
    first.deletions = 3;

    h.run(vec![
        prs(vec![first, pr(4830, "Rate limits")]),
        key(KeyCode::Char('q')),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[0].contains("My PRs (2)"), "{screen}");
    assert!(rows[1].starts_with("│▌ ✓ ↑ #4821 Retry hooks"), "{screen}");
    assert!(rows[1].contains("2h│"), "{screen}");
    assert!(
        rows[2].starts_with("│▌   webapp · webhook-retry · +12 −3"),
        "{screen}"
    );
    assert!(rows[3].starts_with("│▌   checks: success"), "{screen}");
    assert!(rows[4].starts_with("│  ✓ ↑ #4830 Rate limits"), "{screen}");
    assert!(!screen.contains("1 ✓"), "no row numbers: {screen}");
}

#[test]
fn an_open_pull_request_draws_a_green_up_arrow_by_default() {
    let mut h = Harness::new();

    h.run(vec![prs(vec![pr(1, "a")])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ ↑ #1 a"), "{screen}");
    assert_eq!(h.cell(5, 1).fg, Color::Green);
}

#[test]
fn a_draft_draws_a_grey_approximately_sign_by_default() {
    let mut h = Harness::new();
    let mut draft = pr(1, "a");
    draft.is_draft = true;

    h.run(vec![prs(vec![draft])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ ≈ #1 a"), "{screen}");
    assert_eq!(h.cell(5, 1).fg, Color::DarkGray);
}

#[test]
fn a_pull_request_in_the_merge_queue_draws_a_yellow_right_arrow_by_default() {
    let mut h = Harness::new();
    let mut queued = pr(1, "a");
    queued.queue_position = Some(2);

    h.run(vec![prs(vec![queued])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ → #1 a"), "{screen}");
    assert_eq!(h.cell(5, 1).fg, Color::Yellow);
}

#[test]
fn with_nerd_icons_a_pull_request_icon_is_green_when_open_and_grey_when_draft() {
    let mut h = Harness::with_config(160, 12, nerd());
    let open = pr(1, "a");
    let mut draft = pr(2, "b");
    draft.is_draft = true;

    h.run(vec![prs(vec![open, draft])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ \u{f407} #1 a"), "{screen}");
    assert!(rows[4].starts_with("│  ✓ \u{f4dd} #2 b"), "{screen}");
    assert!(!rows[5].contains("draft"), "{screen}");
    assert_eq!(h.cell(5, 1).fg, Color::Green);
    assert_eq!(h.cell(5, 4).fg, Color::DarkGray);
}

#[test]
fn with_nerd_icons_a_pull_request_in_the_merge_queue_shows_the_merge_queue_icon_in_yellow() {
    let mut h = Harness::with_config(160, 12, nerd());
    let mut queued = pr(1, "a");
    queued.queue_position = Some(2);

    h.run(vec![prs(vec![queued])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ \u{f4db} #1 a"), "{screen}");
    assert_eq!(h.cell(5, 1).fg, Color::Yellow);
}

#[test]
fn queued_pull_requests_come_first_then_open_then_drafts() {
    let mut h = Harness::with_size(160, 16);
    let mut draft = pr(1, "draft");
    draft.is_draft = true;
    let open = pr(2, "open");
    let mut second = pr(3, "second in queue");
    second.queue_position = Some(2);
    let mut first = pr(4, "first in queue");
    first.queue_position = Some(1);

    h.run(vec![prs(vec![draft, open, second, first])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].contains("#4 first in queue"), "{screen}");
    assert!(rows[4].contains("#3 second in queue"), "{screen}");
    assert!(rows[7].contains("#2 open"), "{screen}");
    assert!(rows[10].contains("#1 draft"), "{screen}");
}

#[test]
fn check_glyphs_are_colored_by_state_and_the_age_is_dim() {
    use conveyor::model::prs::CheckState;
    use ratatui::style::Modifier;
    let mut h = Harness::new();
    let mut failing = pr(1, "a");
    failing.checks = CheckState::Failure;
    let mut pending = pr(2, "b");
    pending.checks = CheckState::Pending;
    let ok = pr(3, "c");

    h.run(vec![prs(vec![failing, pending, ok])]).unwrap();

    assert_eq!(h.cell(3, 1).fg, Color::Red);
    assert_eq!(h.cell(3, 4).fg, Color::Yellow);
    assert_eq!(h.cell(3, 7).fg, Color::Green);
    assert!(h.cell(37, 1).modifier.contains(Modifier::DIM), "age is dim");
    assert!(h.cell(1, 1).fg == Color::Cyan, "the selection bar is cyan");
    assert!(
        h.cell(6, 2).modifier.contains(Modifier::DIM),
        "the meta line is dim"
    );
}

#[test]
fn a_pull_request_in_the_merge_queue_shows_its_position_on_the_row() {
    let mut h = Harness::new();
    let mut queued = pr(4821, "Retry hooks");
    queued.queue_position = Some(2);

    h.run(vec![prs(vec![queued, pr(4830, "Rate limits")])])
        .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].contains("#4821 Retry hooks"), "{screen}");
    assert!(rows[1].contains("⇥2 2h"), "{screen}");
    assert!(!rows[4].contains("⇥"), "{screen}");
}

#[test]
fn the_selection_bar_runs_down_every_line_of_the_selected_card() {
    let mut h = Harness::new();

    h.run(vec![prs(three()), key(KeyCode::Char('j'))]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    for (y, row) in rows.iter().enumerate().take(7).skip(4) {
        assert!(
            row.starts_with("│▌"),
            "line {y} of the selected card: {screen}"
        );
        assert_eq!(h.cell(1, cells(y)).fg, Color::Cyan, "line {y} is cyan");
    }
    for y in [1, 2, 3, 7, 8, 9] {
        assert!(
            !rows[y].starts_with("│▌"),
            "line {y} belongs to another card: {screen}"
        );
    }
    assert!(
        rows[5].starts_with("│▌   webapp"),
        "the text still starts at the same column: {screen}"
    );
}

#[test]
fn only_the_focused_column_highlights_its_selected_card() {
    let mut h = Harness::new();

    h.run(vec![
        prs(three()),
        queue(vec![entry(1, 4821, "alice", "Retry webhooks")]),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ ↑ #1 a"), "{screen}");
    assert_eq!(
        screen.matches('▌').count(),
        3,
        "one bar per line of the one selected card: {screen}"
    );

    h.run(vec![key(KeyCode::Char('l'))]).unwrap();

    let screen = h.screen();
    assert!(
        !screen.lines().nth(1).unwrap().starts_with("│▌"),
        "the PR card lost its bar: {screen}"
    );
    assert!(
        screen.contains("▌ ○ #4821 Retry webhooks"),
        "the queue card took it: {screen}"
    );
    assert_eq!(screen.matches('▌').count(), 3, "still only one card");
}

#[test]
fn a_pull_request_with_auto_merge_on_says_so_on_its_meta_line() {
    let mut h = Harness::new();
    let mut auto = pr(1, "a");
    auto.head_ref = "retry".to_string();
    auto.auto_merge = true;

    h.run(vec![prs(vec![auto, pr(2, "b")])]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(
        rows[2].starts_with("│▌   webapp · auto-merge · retry"),
        "{screen}"
    );
    assert!(!rows[5].contains("auto-merge"), "{screen}");
}

#[test]
fn a_card_with_a_write_on_its_way_spins_and_names_the_action() {
    let mut h = Harness::new();
    let mut draft = pr(1, "a");
    draft.is_draft = true;

    h.run(vec![
        prs(vec![draft]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
    ])
    .unwrap();

    let screen = h.screen();
    let (title, meta) = card(&screen, "#1 a");
    assert!(title.contains('⠋'), "{screen}");
    assert!(!title.contains('✓'), "{screen}");
    assert!(meta.starts_with("│▌   marking ready… · webapp"), "{screen}");
}

#[test]
fn a_card_returns_to_its_check_glyph_when_the_result_lands() {
    let mut h = Harness::new();
    let mut draft = pr(1, "a");
    draft.is_draft = true;

    h.run(vec![
        prs(vec![draft]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
        Ok(Input::StatusChanged(
            status_target(1, "a", StatusChange::Ready),
            Ok(()),
        )),
    ])
    .unwrap();

    let screen = h.screen();
    let (title, meta) = card(&screen, "#1 a");
    assert!(title.contains('✓'), "{screen}");
    assert!(!title.contains('⠋'), "{screen}");
    assert!(!meta.contains("marking ready…"), "{screen}");
}

#[test]
fn two_busy_cards_each_name_their_own_action() {
    let mut h = Harness::new();

    h.run(vec![
        prs(vec![pr(1, "a"), pr(2, "b")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('m')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    let screen = h.screen();
    let (_, first) = card(&screen, "#1 a");
    let (_, second) = card(&screen, "#2 b");
    assert!(first.contains("converting to draft… · webapp"), "{screen}");
    assert!(second.contains("merging… · webapp"), "{screen}");
}

#[test]
fn a_check_that_no_longer_fits_after_a_wide_one_is_counted_instead() {
    let mut h = Harness::new();
    let mut failing = pr(4821, "Retry hooks");
    failing.checks_detail = vec![
        check("修复修复修复修复修复修复", CheckConclusion::Failure),
        check("api / test", CheckConclusion::Failure),
    ];

    h.run(vec![prs(vec![failing]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("✗ 修"), "{screen}");
    assert!(!screen.contains("✗ api"), "{screen}");
    assert!(checks_line(&screen, "#4821").ends_with(" +1"), "{screen}");
}

#[test]
fn two_unhappy_checks_are_both_named_without_a_count() {
    let mut h = Harness::new();
    let mut mixed = pr(4821, "Retry hooks");
    mixed.checks_detail = vec![
        check("build", CheckConclusion::Pending),
        check("lint", CheckConclusion::Failure),
        check("unit", CheckConclusion::Success),
    ];

    h.run(vec![prs(vec![mixed]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(checks_line(&screen, "#4821"), "▌   ✗ lint ● build");
}

#[test]
fn more_than_two_unhappy_checks_name_two_and_count_the_rest() {
    let mut h = Harness::new();
    let mut running = pr(4821, "Retry hooks");
    running.checks_detail = vec![
        check("lint", CheckConclusion::Pending),
        check("unit", CheckConclusion::Pending),
        check("e2e", CheckConclusion::Pending),
        check("docs", CheckConclusion::Pending),
    ];

    h.run(vec![prs(vec![running]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(checks_line(&screen, "#4821"), "▌   ● lint ● unit +2");
    assert_eq!(colour_at(&h, "+2"), Color::Yellow);
}

#[test]
fn a_hidden_failing_check_makes_the_count_red() {
    let mut h = Harness::new();
    let mut failing = pr(4821, "Retry hooks");
    failing.checks_detail = vec![
        check("build", CheckConclusion::Pending),
        check("lint", CheckConclusion::Failure),
        check("unit", CheckConclusion::Failure),
        check("e2e", CheckConclusion::Failure),
    ];

    h.run(vec![prs(vec![failing]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(checks_line(&screen, "#4821"), "▌   ✗ lint ✗ unit +2");
    assert_eq!(colour_at(&h, "+2"), Color::Red);
}

#[test]
fn a_count_of_running_checks_behind_two_failures_is_yellow() {
    let mut h = Harness::new();
    let mut failing = pr(4821, "Retry hooks");
    failing.checks_detail = vec![
        check("build", CheckConclusion::Pending),
        check("lint", CheckConclusion::Failure),
        check("unit", CheckConclusion::Failure),
    ];

    h.run(vec![prs(vec![failing]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(checks_line(&screen, "#4821"), "▌   ✗ lint ✗ unit +1");
    assert_eq!(colour_at(&h, "+1"), Color::Yellow);
}

#[test]
fn at_the_narrowest_column_the_first_name_is_cut_so_the_count_still_shows() {
    let mut h = Harness::with_size(144, 12);
    let mut partitioned = pr(4821, "Retry hooks");
    partitioned.checks_detail = (1..=16)
        .map(|n| {
            check(
                &format!("acme/api / Tests ({n}) / Partition {n} of 16"),
                CheckConclusion::Pending,
            )
        })
        .collect();

    h.run(vec![prs(vec![partitioned]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert_eq!(
        checks_line(&screen, "#4821"),
        "▌   ● acme/api / Tests (1) / … +15"
    );
}

#[test]
fn at_the_narrowest_column_a_cut_cjk_name_leaves_room_for_the_count() {
    let mut h = Harness::with_size(144, 12);
    let mut failing = pr(4821, "Retry hooks");
    failing.checks_detail = vec![
        check(&"修复".repeat(8), CheckConclusion::Failure),
        check(&"修复".repeat(8), CheckConclusion::Failure),
        check(&"修复".repeat(8), CheckConclusion::Failure),
    ];

    h.run(vec![prs(vec![failing]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    let line = checks_line(&screen, "#4821");
    assert!(line.starts_with("▌   ✗ 修"), "{screen}");
    assert!(line.ends_with("… +2"), "{screen}");
}

#[test]
fn a_title_with_a_variation_selector_emoji_keeps_the_age_on_the_card() {
    let mut h = Harness::new();

    h.run(vec![
        prs(vec![pr(
            4821,
            "♻️ refactor the webhook retries and every backoff",
        )]),
        key(KeyCode::Char('q')),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].contains("♻"), "{screen}");
    assert!(rows[1].contains(" 2h│"), "{screen}");
}

#[test]
fn a_single_failing_check_longer_than_the_card_is_cut_with_an_ellipsis() {
    let mut h = Harness::new();
    let mut ascii = pr(4821, "Retry hooks");
    ascii.checks_detail = vec![Check {
        name: "integration / postgres / every webhook retry path".to_string(),
        conclusion: CheckConclusion::Failure,
        ..Default::default()
    }];
    let mut wide = pr(4830, "Rate limits");
    wide.checks_detail = vec![Check {
        name: "修复修复修复修复修复修复修复修复修复修复".to_string(),
        conclusion: CheckConclusion::Failure,
        ..Default::default()
    }];

    h.run(vec![prs(vec![ascii, wide]), key(KeyCode::Char('q'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("✗ integration / postgres"), "{screen}");
    assert!(screen.contains("✗ 修"), "{screen}");
}

fn checks_line(screen: &str, title: &str) -> String {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(title))
        .expect("a card with that title");
    lines[at + 2]
        .split('│')
        .nth(1)
        .unwrap_or_default()
        .trim_end()
        .to_string()
}

fn colour_at(h: &Harness, text: &str) -> Color {
    let screen = h.screen();
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(text))
        .expect("a line holding that text");
    let x = line[..line.find(text).unwrap()].chars().count();
    h.cell(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
        .fg
}

fn check(name: &str, conclusion: CheckConclusion) -> Check {
    Check {
        name: name.to_string(),
        conclusion,
        ..Check::default()
    }
}

fn card(screen: &str, title: &str) -> (String, String) {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(title))
        .expect("a card with that title");
    (lines[at].to_string(), lines[at + 1].to_string())
}
