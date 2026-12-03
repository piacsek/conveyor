use std::time::Duration;

use conveyor::app::{Input, News};
use conveyor::config::{Config, Icons};
use conveyor::model::health::{EventKind, Pull};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{midnight, opened, read, rights, this_year, today};
use crate::support::{Harness, entry, health_event, key, queue_in};

#[test]
fn a_kicked_pull_request_merged_unchanged_shows_under_insights() {
    let mut h = opened();

    h.run(vec![read(today())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ * Insights  "), "{screen}");
    assert!(
        screen.contains(
            "│   1 kicked pull request merged unchanged: the checks that kicked it were     │"
        ),
        "{screen}"
    );
    assert!(screen.contains("│   likely flaky      "), "{screen}");
}

#[test]
fn several_kicked_pull_requests_merged_unchanged_read_in_the_plural() {
    let mut h = opened();

    h.run(vec![reading(merged_unchanged(3))]).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains(
            "│   3 kicked pull requests merged unchanged: the checks that kicked them were  │"
        ),
        "{screen}"
    );
    assert!(screen.contains("│   likely flaky      "), "{screen}");
}

#[test]
fn the_insights_heading_is_a_nerd_lightbulb_with_nerd_icons() {
    let mut config = Config::default();
    config.ui.icons = Icons::Nerd;
    let mut h = Harness::with_config(120, 34, config);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();

    assert!(
        h.screen().contains("│ \u{f0eb} Insights  "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_insights_section_sits_under_the_tree_after_a_blank_line() {
    let mut h = opened();

    h.run(vec![read(today())]).unwrap();

    let screen = h.screen();
    let lines: Vec<&str> = screen.lines().collect();
    let last = lines
        .iter()
        .position(|line| line.contains("└ removed otherwise "))
        .unwrap();
    assert!(lines[last + 1].contains("│                "), "{screen}");
    assert!(lines[last + 2].contains("│ * Insights "), "{screen}");
}

#[test]
fn no_pull_request_merged_unchanged_draws_no_insights() {
    let mut h = opened();

    h.run(vec![reading(kicked_only())]).unwrap();

    assert!(!h.screen().contains("Insights"), "{}", h.screen());
}

#[test]
fn without_insights_the_chart_gets_its_lines_back() {
    let mut h = short();

    h.run(vec![reading(kicked_only())]).unwrap();

    assert_eq!(plot_rows(&h.screen()), 8, "{}", h.screen());
}

#[test]
fn insights_take_their_lines_from_the_chart() {
    let mut h = short();

    h.run(vec![reading(merged_unchanged(1))]).unwrap();

    assert_eq!(plot_rows(&h.screen()), 4, "{}", h.screen());
}

#[test]
fn the_insight_wraps_under_its_indent_in_a_narrow_popup() {
    let mut h = Harness::with_size(40, 40);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("│   1 kicked pull request merged       │"),
        "{screen}"
    );
    assert!(
        screen.contains("│   unchanged: the checks that kicked  │"),
        "{screen}"
    );
    assert!(
        screen.contains("│   it were likely flaky               │"),
        "{screen}"
    );
}

#[test]
fn insights_never_take_the_rows_of_a_chart_that_fits_without_them() {
    let mut h = sized(120, 20);

    h.run(vec![read(today())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("0 ┼"), "{screen}");
    assert!(!screen.contains("Insights"), "{screen}");
}

#[test]
fn an_odd_chart_too_short_for_a_half_tick_keeps_its_rows() {
    let mut h = sized(120, 20);

    h.run(vec![reading(two_kicks_in_one_hour())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│   2 ┤"), "{screen}");
    assert_eq!(plot_rows(&screen), 3, "{screen}");
}

#[test]
fn a_popup_too_narrow_for_the_insight_draws_no_heading() {
    let mut h = sized(6, 60);

    h.run(vec![read(today())]).unwrap();

    assert!(!h.screen().contains("*…"), "{}", h.screen());
}

#[test]
fn a_popup_too_narrow_for_the_chart_keeps_room_for_insights() {
    let mut h = sized(20, 24);

    h.run(rights(4)).unwrap();
    h.run(vec![read(this_year())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("too narrow"), "{screen}");
    assert!(screen.contains("│ * Insights"), "{screen}");
    assert!(screen.contains("│   1 kicked pull"), "{screen}");
}

#[test]
fn a_popup_with_room_for_one_insight_keeps_the_flaky_one() {
    let mut h = sized(120, 22);
    let mut pulls = merged_unchanged(1);
    pulls.extend(skipped_the_queue(1));

    h.run(vec![reading(pulls)]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ * Insights"), "{screen}");
    assert!(
        screen.contains("kicked pull request merged unchanged"),
        "{screen}"
    );
    assert!(!screen.contains("without going through"), "{screen}");
}

#[test]
fn a_merge_that_skipped_the_queue_shows_under_insights_on_its_own() {
    let mut h = opened();

    h.run(vec![reading(skipped_the_queue(1))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ * Insights  "), "{screen}");
    assert!(
        screen.contains("│   1 pull request merged without going through the merge queue  "),
        "{screen}"
    );
    assert!(!screen.contains("flaky"), "{screen}");
}

#[test]
fn several_merges_that_skipped_the_queue_read_in_the_plural() {
    let mut h = opened();

    h.run(vec![reading(skipped_the_queue(48))]).unwrap();

    assert!(
        h.screen()
            .contains("│   48 pull requests merged without going through the merge queue  "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_skipped_merges_follow_the_flaky_kicks() {
    let mut h = opened();
    let mut pulls = merged_unchanged(2);
    pulls.extend(skipped_the_queue(3));

    h.run(vec![reading(pulls)]).unwrap();

    let screen = h.screen();
    let lines: Vec<&str> = screen.lines().collect();
    let heading = lines
        .iter()
        .position(|line| line.contains("│ * Insights "))
        .unwrap();
    assert!(
        lines[heading + 1].contains("│   2 kicked pull requests merged unchanged:"),
        "{screen}"
    );
    assert!(lines[heading + 2].contains("│   likely flaky "), "{screen}");
    assert!(
        lines[heading + 3].contains("│   3 pull requests merged without going through the"),
        "{screen}"
    );
}

fn sized(width: u16, height: u16) -> Harness {
    let mut h = Harness::with_size(width, height);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
    ])
    .unwrap();
    h
}

fn short() -> Harness {
    let mut h = Harness::with_size(120, 25);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
    ])
    .unwrap();
    h
}

fn reading(pulls: Vec<Pull>) -> std::io::Result<Input> {
    Ok(Input::Health(today(), News::Read(Ok(pulls))))
}

fn kicked_only() -> Vec<Pull> {
    vec![Pull {
        number: 7,
        events: vec![
            health_event(midnight() + Duration::from_secs(1800), EventKind::Queued),
            health_event(midnight() + Duration::from_secs(3600), EventKind::Kicked),
        ],
        ..Default::default()
    }]
}

fn skipped_the_queue(count: u64) -> Vec<Pull> {
    let mut pulls = kicked_only();
    pulls.extend((0..count).map(|number| Pull {
        number: 100 + number,
        events: vec![health_event(
            midnight() + Duration::from_secs(7200),
            EventKind::Merged,
        )],
        ..Default::default()
    }));
    pulls
}

fn two_kicks_in_one_hour() -> Vec<Pull> {
    let add = health_event(midnight() + Duration::from_secs(3600), EventKind::Queued);
    let kick = health_event(midnight() + Duration::from_secs(3600), EventKind::Kicked);
    vec![Pull {
        number: 7,
        events: vec![add.clone(), kick.clone(), add, kick],
        ..Default::default()
    }]
}

fn merged_unchanged(count: u64) -> Vec<Pull> {
    (0..count)
        .map(|number| Pull {
            number,
            events: vec![
                health_event(midnight() + Duration::from_secs(1800), EventKind::Queued),
                health_event(midnight() + Duration::from_secs(3600), EventKind::Kicked),
                health_event(midnight() + Duration::from_secs(5400), EventKind::Queued),
                health_event(
                    midnight() + Duration::from_secs(7200),
                    EventKind::LeftMerged,
                ),
                health_event(midnight() + Duration::from_secs(7200), EventKind::Merged),
            ],
            ..Default::default()
        })
        .collect()
}

fn plot_rows(screen: &str) -> usize {
    let lines: Vec<&str> = screen.lines().collect();
    let top = lines.iter().position(|line| line.contains(" ┤")).unwrap();
    let axis = lines.iter().position(|line| line.contains("0 ┼")).unwrap();
    axis - top
}
