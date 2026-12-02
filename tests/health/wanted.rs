use conveyor::app::{HealthKey, Input, News};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{asked, last_year, read_today, rights, this_year, today};
use crate::support::key;

#[test]
fn the_reading_wanted_is_the_period_on_screen() {
    let mut h = read_today();

    h.run(rights(5)).unwrap();

    assert_eq!(wanted(&h), Some(last_year()));
}

#[test]
fn a_closed_popup_wants_no_reading() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();

    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert_eq!(wanted(&h), None);
}

#[test]
fn an_abandoned_reading_is_asked_again_on_coming_back() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();
    h.run(vec![abandoned(this_year())]).unwrap();
    h.requests.clear();

    h.run(vec![key(KeyCode::Left)]).unwrap();

    assert_eq!(h.requests, vec![asked(this_year())]);
}

#[test]
fn an_abandoned_reading_of_the_period_on_screen_is_asked_again() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();
    h.requests.clear();

    h.run(vec![abandoned(this_year())]).unwrap();

    assert_eq!(h.requests, vec![asked(this_year())]);
    assert!(
        h.screen().contains("reading pull requests…"),
        "{}",
        h.screen()
    );
}

#[test]
fn an_abandoned_reading_of_today_leaves_the_reading_of_today_alone() {
    let mut h = read_today();
    h.run(rights(1)).unwrap();

    h.run(vec![abandoned(today()), key(KeyCode::Left)]).unwrap();

    assert!(h.screen().contains("queued 7"), "{}", h.screen());
}

fn wanted(h: &crate::support::Harness) -> Option<HealthKey> {
    h.app.health_wanted.lock().unwrap().clone()
}

fn abandoned(key: HealthKey) -> std::io::Result<Input> {
    Ok(Input::Health(key, News::Abandoned))
}
