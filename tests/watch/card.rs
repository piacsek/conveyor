use conveyor::config::{Config, Icons};
use ratatui::style::Color;

use crate::helpers::{tall, watchable, watched};
use crate::support::{Harness, prs};

#[test]
fn a_watched_card_draws_a_cyan_eye_after_the_pull_request_icon() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(
        rows[1].starts_with("│▌ ✓ ↑ ◉ #4821 Retry hooks"),
        "{screen}"
    );
    assert_eq!(h.cell(7, 1).fg, Color::Cyan);
}

#[test]
fn a_card_nobody_watches_has_no_eye() {
    let mut h = tall();

    h.run(vec![prs(vec![watchable(4821, "Retry hooks")])])
        .unwrap();

    assert!(!h.screen().contains('◉'), "{}", h.screen());
}

#[test]
fn with_nerd_icons_the_eye_is_the_octicon() {
    let mut config = Config::default();
    config.ui.icons = Icons::Nerd;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(
        rows[1].starts_with("│▌ ✓ \u{f407} \u{f441} #4821 Retry hooks"),
        "{screen}"
    );
}

#[test]
fn a_watched_card_with_a_long_cjk_title_keeps_its_age_in_the_narrowest_column() {
    let mut config = Config::default();
    config.ui.min_column_width = 36;
    let mut h = Harness::with_config(144, 20, config);
    watched(
        &mut h,
        watchable(4821, "修复修复修复修复修复修复修复修复修复修复修复修复"),
    );

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    let first = rows[1].split("││").next().unwrap_or_default();
    assert!(first.contains('◉'), "{screen}");
    assert!(first.contains('…'), "{screen}");
    assert!(first.ends_with(" 2h"), "{screen}");
}
