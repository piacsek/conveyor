use std::time::Duration;

use conveyor::app::{HealthKey, Input, News};
use conveyor::model::health::{EventKind, Period, Pull};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{DAY, midnight, opened, progress, read, read_today, today};
use crate::support::{Harness, entry, health_event, key, queue_in, tick_at, tick_at_ms};

#[test]
fn the_y_axis_has_round_ticks_up_to_the_most_kicks_in_a_bar() {
    let h = read_today();

    let screen = h.screen();
    assert!(screen.contains("Insights"), "{screen}");
    assert!(screen.contains("│ 2 ┤"), "{screen}");
    assert!(screen.contains("│ 1 ┤"), "{screen}");
    assert!(screen.contains("│ 0 ┼───"), "{screen}");
}

#[test]
fn today_draws_a_bar_an_hour_in_red_eighth_blocks() {
    let h = read_today();

    let screen = h.screen();
    assert!(
        above(&screen, "0 ┼").contains("  │      ██          ██     "),
        "{screen}"
    );
}

#[test]
fn a_kick_counts_in_the_bar_of_its_add() {
    let mut h = opened();

    h.run(vec![Ok(Input::Health(
        today(),
        News::Read(Ok(add_before_seven_kicked_after())),
    ))])
    .unwrap();

    let screen = h.screen();
    assert!(
        above(&screen, "0 ┼").contains("│                  ██    "),
        "{screen}"
    );
}

#[test]
fn today_labels_every_six_hours() {
    let h = read_today();

    assert!(
        h.screen()
            .contains("00:00             06:00             12:00             18:00"),
        "{}",
        h.screen()
    );
}

#[test]
fn the_selected_bar_is_marked_under_the_axis() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
    ])
    .unwrap();

    assert!(
        line_with(&h.screen(), "0 ┼").contains("0 ┼──────────────────▲─"),
        "{}",
        h.screen()
    );
}

#[test]
fn the_scope_line_says_when_the_period_was_read() {
    let h = read_today();

    assert!(
        h.screen().contains("today · read at 08:00:00"),
        "{}",
        h.screen()
    );
}

#[test]
fn this_month_labels_a_week_apart() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Right),
        key(KeyCode::Right),
        read(this_month()),
    ])
    .unwrap();

    let labels = line_with(&h.screen(), "Jan 1 ");
    assert!(labels.contains("Jan 8"), "{}", h.screen());
    assert!(labels.contains("Jan 15"), "{}", h.screen());
    assert!(labels.contains("Jan 29"), "{}", h.screen());
}

#[test]
fn a_february_draws_no_label_past_its_last_day() {
    let february = HealthKey {
        period: Period::Month,
        since: std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_801_440_000),
        ..today()
    };
    let mut h = Harness::with_size(120, 34);
    h.run(vec![
        tick_at(1_801_440_000 + 9 * DAY),
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        key(KeyCode::Right),
        key(KeyCode::Right),
        Ok(Input::Health(february, News::Read(Ok(Vec::new())))),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Feb 22"), "{screen}");
    assert!(!screen.contains("Mar 1"), "{screen}");
}

#[test]
fn the_loading_patch_sweeps_in_the_accent_colour() {
    let mut h = opened();

    h.run(vec![progress(today(), 1, 2), tick_at_ms(1_800_000_000_500)])
        .unwrap();

    assert!(h.screen().contains("▒▓█▓▒░░"), "{}", h.screen());
}

#[test]
fn a_popup_too_short_for_the_insights_keeps_the_tree_and_no_half_sentence() {
    let mut h = Harness::with_size(120, 14);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("too short for the chart"), "{screen}");
    assert!(screen.contains("│ queued                7  "), "{screen}");
    assert!(
        screen.contains("└ removed otherwise   1   14.3%"),
        "{screen}"
    );
    assert!(!screen.contains("Insights"), "{screen}");
    assert!(!screen.contains("kicked pull request"), "{screen}");
}

#[test]
fn a_very_narrow_popup_still_marks_each_cut_label() {
    let mut h = Harness::with_size(16, 40);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ …   7        │"), "{screen}");
    assert!(screen.contains("│ …   3   42.… │"), "{screen}");
}

fn add_before_seven_kicked_after() -> Vec<Pull> {
    vec![Pull {
        number: 7,
        url: "https://github.com/acme/webapp/pull/7".to_string(),
        events: vec![
            health_event(
                midnight() + Duration::from_secs(6 * 3600 + 50 * 60),
                EventKind::Queued,
            ),
            health_event(
                midnight() + Duration::from_secs(7 * 3600 + 10 * 60),
                EventKind::Kicked,
            ),
        ],
        ..Default::default()
    }]
}

fn line_with(screen: &str, needle: &str) -> String {
    screen
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_default()
        .to_string()
}

fn above(screen: &str, needle: &str) -> String {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(needle))
        .unwrap_or_default();
    lines[at.saturating_sub(1)].to_string()
}

fn this_month() -> HealthKey {
    HealthKey {
        period: Period::Month,
        since: midnight() - std::time::Duration::from_secs(14 * DAY),
        ..today()
    }
}
