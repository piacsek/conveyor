use std::time::{Duration, UNIX_EPOCH};

use conveyor::app::{HealthKey, Input, News, Request};
use conveyor::model::health::{EventKind, Period, Pull};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    DAY, JAN_1_2027, asked, count, last_three_months, last_year, midnight, read, read_today,
    rights, this_year, today,
};
use crate::support::{Harness, NOW, entry, health_event, health_key, key, queue_in, tick_at};

#[test]
fn right_after_this_month_reaches_last_three_months() {
    let mut h = read_today();

    h.run(rights(3)).unwrap();

    assert_eq!(h.requests.last(), Some(&asked(last_three_months())));
}

#[test]
fn right_after_the_last_three_months_reaches_this_year() {
    let mut h = read_today();

    h.run(rights(4)).unwrap();

    assert_eq!(h.requests.last(), Some(&asked(this_year())));
}

#[test]
fn right_after_this_year_reaches_last_year() {
    let mut h = read_today();

    h.run(rights(5)).unwrap();

    assert_eq!(h.requests.last(), Some(&asked(last_year())));
    assert!(h.screen().contains("last year"), "{}", h.screen());
}

#[test]
fn right_stops_at_last_year() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();
    h.requests.clear();

    h.run(vec![read(last_year()), key(KeyCode::Right)]).unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
}

#[test]
fn last_year_once_read_is_not_asked_again_on_coming_back() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();
    h.run(vec![read(last_year())]).unwrap();
    h.requests.clear();

    h.run(vec![
        key(KeyCode::Left),
        key(KeyCode::Esc),
        key(KeyCode::Char('H')),
    ])
    .unwrap();
    h.run(rights(5)).unwrap();

    assert!(!h.requests.contains(&asked(last_year())));
    assert!(h.screen().contains("last year · read at"), "{}", h.screen());
}

#[test]
fn a_new_year_reads_last_year_again_and_drops_the_year_before() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();
    h.run(vec![read(last_year())]).unwrap();

    h.run(vec![
        tick_at(JAN_1_2028 + 3600),
        key(KeyCode::Esc),
        key(KeyCode::Char('H')),
    ])
    .unwrap();
    h.run(rights(5)).unwrap();

    let ended = health_key(Period::LastYear, this_year().since);
    assert_eq!(h.requests.last(), Some(&asked(ended)));
    assert!(!h.app.health.contains_key(&last_year()));
}

#[test]
fn only_last_year_is_searched_up_to_its_end() {
    assert_eq!(
        last_year().until(0),
        Some(UNIX_EPOCH + Duration::from_secs(JAN_1_2027))
    );
    assert_eq!(this_year().until(0), None);
}

#[test]
fn this_year_draws_a_bar_a_week_from_the_first_of_january() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();

    h.run(vec![read(this_year()), key(KeyCode::Char('h'))])
        .unwrap();

    assert!(h.screen().contains("Jan 15–Jan 21"), "{}", h.screen());
    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn this_year_labels_the_start_of_each_quarter() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();

    h.run(vec![read(this_year())]).unwrap();

    let labels = line_with(&h.screen(), "Jan ");
    assert!(labels.contains("Apr"), "{}", h.screen());
    assert!(labels.contains("Jul"), "{}", h.screen());
    assert!(labels.contains("Oct"), "{}", h.screen());
}

#[test]
fn the_last_three_months_draw_a_bar_every_two_days_from_three_months_ago() {
    let mut h = read_today();
    h.run(rights(3)).unwrap();

    h.run(vec![read(last_three_months())]).unwrap();

    h.run((0..47).map(|_| key(KeyCode::Char('h'))).collect())
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Oct 15–Oct 16"), "{screen}");
    assert!(
        screen.contains("kicked pull requests per 2 days"),
        "{screen}"
    );
}

#[test]
fn the_last_three_months_label_the_first_of_each_month_they_hold() {
    let mut h = read_today();
    h.run(rights(3)).unwrap();

    h.run(vec![read(last_three_months())]).unwrap();

    let labels = line_with(&h.screen(), "Nov 1 ");
    assert!(labels.contains("Dec 1"), "{}", h.screen());
    assert!(labels.contains("Jan 1"), "{}", h.screen());
    assert!(!labels.contains("Oct"), "{}", h.screen());
}

#[test]
fn the_last_three_months_starting_on_a_first_label_their_first_bar() {
    let mut h = read_today();
    let first_of_february = NOW + 17 * DAY;
    h.run(vec![tick_at(first_of_february)]).unwrap();
    h.run(rights(3)).unwrap();
    let since = midnight() + Duration::from_secs(17 * DAY) - Duration::from_secs(92 * DAY);

    h.run(vec![read(health_key(Period::ThreeMonths, since))])
        .unwrap();

    let labels = line_with(&h.screen(), "Dec 1");
    assert!(labels.contains("Nov 1"), "{}", h.screen());
}

#[test]
fn the_last_three_months_say_so_under_the_chart() {
    let mut h = read_today();
    h.run(rights(3)).unwrap();

    h.run(vec![read(last_three_months())]).unwrap();

    assert!(
        h.screen().contains("last 3 months · read at"),
        "{}",
        h.screen()
    );
}

#[test]
fn h_on_last_year_first_selects_its_last_bar() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();

    h.run(vec![read(last_year()), key(KeyCode::Char('h'))])
        .unwrap();

    assert!(h.screen().contains("Thu Dec 31"), "{}", h.screen());
}

#[test]
fn this_month_too_narrow_for_its_days_draws_a_bar_every_two_days() {
    let mut h = Harness::with_size(36, 40);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
        key(KeyCode::Right),
        key(KeyCode::Right),
        read(this_month()),
        key(KeyCode::Char('h')),
    ])
    .unwrap();

    assert!(h.screen().contains("Jan 15–Jan 16"), "{}", h.screen());
}

#[test]
fn a_year_whose_tick_labels_leave_too_few_columns_for_its_bars_says_so() {
    let mut h = Harness::with_size(21, 40);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();
    h.run(rights(4)).unwrap();

    h.run(vec![Ok(Input::Health(
        this_year(),
        News::Read(Ok(nine_kicks())),
    ))])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("too narrow"), "{screen}");
    assert!(screen.contains("│ ├ k…   9   100.0% │"), "{screen}");
}

#[test]
fn a_year_too_wide_for_the_popup_says_so_and_keeps_the_totals() {
    let mut h = Harness::with_size(20, 40);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();
    h.run(rights(4)).unwrap();

    h.run(vec![read(this_year())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("too narrow"), "{screen}");
    assert!(screen.contains("│ que…   8         │"), "{screen}");
    assert!(screen.contains("│ ├ k…   3   37.5% │"), "{screen}");
}

#[test]
fn a_narrow_popup_drops_the_periods_before_the_active_one() {
    let mut h = narrow();

    h.run(rights(5)).unwrap();

    assert!(
        h.screen().contains("│ … │ this year │ last year "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_popup_just_wide_enough_for_the_six_periods_shows_them_all() {
    let mut h = Harness::with_size(74, 34);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();

    h.run(rights(5)).unwrap();

    assert!(
        h.screen()
            .contains("│ today │ this week │ this month │ last 3 months │ this year │ last year │"),
        "{}",
        h.screen()
    );
}

#[test]
fn periods_up_to_the_active_one_filling_the_popup_leave_room_for_the_ones_after() {
    let mut h = sized(62);

    h.run(rights(4)).unwrap();

    assert!(
        h.screen()
            .contains("│ … │ this week │ this month │ last 3 months │ this year │ … │"),
        "{}",
        h.screen()
    );
}

#[test]
fn last_year_exactly_filling_the_popup_after_the_drop_keeps_the_periods_before() {
    let mut h = sized(45);

    h.run(rights(5)).unwrap();

    assert!(
        h.screen()
            .contains("│ … │ last 3 months │ this year │ last year │"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_reading_made_on_an_earlier_day_says_which_day() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();

    h.run(vec![read(this_year()), tick_at(NOW + DAY)]).unwrap();

    assert!(
        h.screen().contains("this year · read at Fri Jan 15 08:00 "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_popup_with_room_for_only_the_active_period_shows_it_whole() {
    let mut h = sized(18);

    h.run(rights(2)).unwrap();

    assert!(h.screen().contains("│ … │ this month │"), "{}", h.screen());
}

#[test]
fn a_narrow_popup_cuts_the_periods_after_the_active_one() {
    let h = narrow();

    assert!(
        h.screen()
            .contains("│ today │ this week │ this month │ la… │"),
        "{}",
        h.screen()
    );
}

const JAN_1_2028: u64 = JAN_1_2027 + 365 * DAY;

fn narrow() -> Harness {
    sized(40)
}

fn sized(width: u16) -> Harness {
    let mut h = Harness::with_size(width, 34);
    h.run(vec![
        queue_in(0, "acme/webapp", vec![entry(1, 12, "alice", "Retry")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
    ])
    .unwrap();
    h
}

fn this_month() -> HealthKey {
    HealthKey {
        period: Period::Month,
        since: midnight() - Duration::from_secs(14 * DAY),
        ..today()
    }
}

fn nine_kicks() -> Vec<Pull> {
    let add = health_event(midnight() - Duration::from_secs(5 * DAY), EventKind::Queued);
    let kick = health_event(midnight() - Duration::from_secs(5 * DAY), EventKind::Kicked);
    vec![Pull {
        number: 9,
        events: (0..9).flat_map(|_| [add.clone(), kick.clone()]).collect(),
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
