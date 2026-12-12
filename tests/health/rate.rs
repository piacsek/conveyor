use std::time::Duration;

use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use conveyor::app::{Input, News};
use conveyor::model::health::{EventKind, Pull};

use crate::helpers::{
    count, midnight, pulls, read, read_today, rights, this_week, this_year, today,
};
use crate::support::{Harness, entry, health_event, key, queue_in};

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
    assert!(screen.contains("│  2 ┤"), "{screen}");
    assert!(screen.contains("│  0 ┼"), "{screen}");
    assert!(screen.contains("00:00"), "{screen}");
    assert!(!screen.contains("kicked pull requests per"), "{screen}");
}

#[test]
fn t_shows_the_kick_rate_of_each_bar() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    let screen = h.screen();
    assert!(
        line_above(&screen, "80 ┤").contains("│ kick rate per hour (%) "),
        "{screen}"
    );
    assert!(screen.contains("│ 40 ┤"), "{screen}");
    assert!(screen.contains("│  0 ┼───"), "{screen}");
}

#[test]
fn a_bar_in_rate_mode_is_as_tall_as_its_kicked_share_of_its_queued() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("│    │                  ▃▃                "),
        "{screen}"
    );
    assert!(
        screen.contains("│    │      ▂▂          ██                "),
        "{screen}"
    );
}

#[test]
fn the_totals_keep_their_counts_in_rate_mode() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    assert_eq!(count(&h.screen(), "kicked"), Some(3), "{}", h.screen());
}

#[test]
fn t_again_goes_back_to_the_count() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('t')), key(KeyCode::Char('t'))])
        .unwrap();

    assert!(
        h.screen().contains("│ kicked pull requests per hour "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_rate_stays_on_another_period() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('t')),
        key(KeyCode::Right),
        read(this_week()),
    ])
    .unwrap();

    assert!(
        h.screen().contains("│ kick rate per 3 hours (%) "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_popup_opens_in_count_mode_again() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('t')),
        key(KeyCode::Esc),
        key(KeyCode::Char('H')),
    ])
    .unwrap();

    assert!(
        h.screen().contains("│ kicked pull requests per hour "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_hint_shows_t() {
    let h = read_today();

    assert!(h.screen().contains(" t rate "), "{}", h.screen());
}

#[test]
fn in_rate_mode_the_hint_says_t_goes_back_to_the_count() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    assert!(h.screen().contains(" t count "), "{}", h.screen());
    assert!(!h.screen().contains(" t rate "), "{}", h.screen());
}

#[test]
fn a_selected_bar_names_its_kicks_on_the_scope_line() {
    let h = selected(2, false);

    assert!(
        h.screen().contains("│ Jan 15 06:00–07:00 · 2 kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_bar_of_one_kick_reads_one_kicked() {
    let h = selected(6, false);

    assert!(
        h.screen().contains("│ Jan 15 02:00–03:00 · 1 kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_bar_without_kicks_reads_zero_kicked() {
    let h = selected(1, false);

    assert!(
        h.screen().contains("│ Jan 15 07:00–08:00 · 0 kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn in_rate_mode_a_selected_bar_names_its_kick_rate() {
    let h = selected(2, true);

    assert!(
        h.screen().contains("│ Jan 15 06:00–07:00 · 67% kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn in_rate_mode_a_bar_that_queued_nothing_reads_a_dash() {
    let h = selected(4, true);

    assert!(
        h.screen().contains("│ Jan 15 04:00–05:00 · – kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn in_rate_mode_a_bar_with_adds_and_no_kick_reads_zero() {
    let h = selected(1, true);

    assert!(
        h.screen().contains("│ Jan 15 07:00–08:00 · 0% kicked "),
        "{}",
        h.screen()
    );
}

#[test]
fn the_kicked_row_is_drawn_in_the_bars_red() {
    let h = read_today();

    let (x, y) = at(&h, "├ kicked");
    let (merged_x, merged_y) = at(&h, "├ merged");
    assert_eq!(h.cell(x + 2, y).fg, Color::Red);
    assert_eq!(h.cell(x + 22, y).fg, Color::Red);
    assert_eq!(h.cell(merged_x + 2, merged_y).fg, Color::Reset);
}

#[test]
fn t_on_a_narrow_popup_keeps_the_selected_bar_on_its_span() {
    let mut h = Harness::with_size(60, 34);
    let mut inputs = vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
    ];
    inputs.extend(rights(4));
    inputs.push(read(this_year()));
    inputs.push(key(KeyCode::Char('h')));
    h.run(inputs).unwrap();
    let before = span(&h.screen());

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    assert_eq!(span(&h.screen()), before, "{}", h.screen());
}

#[test]
fn a_rate_chart_where_nothing_was_queued_tops_at_a_hundred() {
    let mut h = popup_with(120, 34, Vec::new());

    h.run(vec![key(KeyCode::Char('t'))]).unwrap();

    assert!(h.screen().contains("│ 100 ┤"), "{}", h.screen());
}

#[test]
fn the_hint_keeps_esc_close_on_a_narrow_popup() {
    let h = popup(42, 40);

    assert!(h.screen().contains("Esc close"), "{}", h.screen());
}

#[test]
fn insights_leave_the_title_its_line() {
    let h = popup(120, 21);

    assert!(
        h.screen().contains("│ kicked pull requests per hour "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_rate_under_half_a_percent_reads_under_one_percent() {
    let mut h = popup_with(120, 34, one_kick_in_many_adds());

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('t')),
    ])
    .unwrap();

    assert!(
        h.screen().contains("│ Jan 15 06:00–07:00 · <1% kicked "),
        "{}",
        h.screen()
    );
}

fn selected(back: usize, rate: bool) -> Harness {
    let mut h = read_today();
    let mut inputs: Vec<_> = (0..=back).map(|_| key(KeyCode::Char('h'))).collect();
    if rate {
        inputs.push(key(KeyCode::Char('t')));
    }
    h.run(inputs).unwrap();
    h
}

fn popup(width: u16, height: u16) -> Harness {
    popup_with(width, height, pulls())
}

fn popup_with(width: u16, height: u16, read: Vec<Pull>) -> Harness {
    let mut h = Harness::with_size(width, height);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        Ok(Input::Health(today(), News::Read(Ok(read)))),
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

fn at(h: &Harness, needle: &str) -> (u16, u16) {
    let screen = h.screen();
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(needle))
        .unwrap();
    let byte = line.find(needle).unwrap();
    let x = line[..byte].chars().count();
    (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
}

fn span(screen: &str) -> String {
    screen
        .lines()
        .find_map(|line| {
            line.split_once(" · ")
                .filter(|(_, rest)| rest.contains("kicked"))
        })
        .map(|(span, _)| span.to_string())
        .unwrap_or_default()
}

fn one_kick_in_many_adds() -> Vec<Pull> {
    let add = midnight() + Duration::from_secs(6 * 3600 + 10 * 60);
    let mut pulls: Vec<Pull> = (0..200)
        .map(|number| Pull {
            number,
            events: vec![health_event(add, EventKind::Queued)],
            ..Default::default()
        })
        .collect();
    pulls.push(Pull {
        number: 999,
        events: vec![
            health_event(add, EventKind::Queued),
            health_event(add + Duration::from_secs(600), EventKind::Kicked),
        ],
        ..Default::default()
    });
    pulls
}
