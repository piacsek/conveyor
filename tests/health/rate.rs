use ratatui::crossterm::event::KeyCode;

use crate::helpers::{read, read_today, rights, this_week, this_year, today};
use crate::support::{Harness, entry, key, queue_in};

#[test]
fn a_title_above_the_chart_names_what_a_bar_counts_and_its_step() {
    let h = read_today();

    let screen = h.screen();
    assert!(
        line_above(&screen, "2 ┤").contains("│ kicked pull requests per hour "),
        "{screen}"
    );
}

#[test]
fn this_week_reads_a_bar_of_three_hours() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Right), read(this_week())]).unwrap();

    assert!(
        h.screen().contains("│ kicked pull requests per 3 hours "),
        "{}",
        h.screen()
    );
}

#[test]
fn this_year_reads_a_bar_of_a_week() {
    let mut h = read_today();
    let mut inputs = rights(4);
    inputs.push(read(this_year()));

    h.run(inputs).unwrap();

    assert!(
        h.screen().contains("│ kicked pull requests per week "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_narrow_popup_cuts_the_title() {
    let h = popup(27, 34);

    assert!(
        h.screen().contains("│ kicked pull requests p… │"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_short_popup_drops_the_title_before_a_chart_row() {
    let h = popup(120, 17);

    let screen = h.screen();
    assert!(screen.contains("│ 2 ┤"), "{screen}");
    assert!(screen.contains("│ 0 ┼"), "{screen}");
    assert!(screen.contains("00:00"), "{screen}");
    assert!(!screen.contains("kicked pull requests per"), "{screen}");
}

fn popup(width: u16, height: u16) -> Harness {
    let mut h = Harness::with_size(width, height);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();
    h
}

fn line_above(screen: &str, needle: &str) -> String {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(needle))
        .unwrap_or_default();
    lines[at.saturating_sub(1)].to_string()
}
