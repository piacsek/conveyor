use std::time::{Duration, UNIX_EPOCH};

use conveyor::app::{HealthKey, Request};
use conveyor::model::health::Period;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{DAY, asked, read, read_today};
use crate::support::{health_key, key, tick_at};

#[test]
fn right_after_this_month_reaches_this_quarter() {
    let mut h = read_today();

    h.run(rights(3)).unwrap();

    assert_eq!(h.requests.last(), Some(&asked(this_quarter())));
}

#[test]
fn right_after_this_quarter_reaches_this_year() {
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

const JAN_1_2027: u64 = 1_798_761_600;
const JAN_1_2028: u64 = JAN_1_2027 + 365 * DAY;

fn rights(count: usize) -> Vec<std::io::Result<conveyor::app::Input>> {
    (0..count).map(|_| key(KeyCode::Right)).collect()
}

fn this_quarter() -> HealthKey {
    health_key(
        Period::Quarter,
        UNIX_EPOCH + Duration::from_secs(JAN_1_2027),
    )
}

fn this_year() -> HealthKey {
    health_key(Period::Year, UNIX_EPOCH + Duration::from_secs(JAN_1_2027))
}

fn last_year() -> HealthKey {
    health_key(
        Period::LastYear,
        UNIX_EPOCH + Duration::from_secs(JAN_1_2027 - 365 * DAY),
    )
}
