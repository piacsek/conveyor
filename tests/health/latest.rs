use std::sync::Arc;

use conveyor::app::{HealthKey, Input, News, Request, run};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    asked, count, last_three_months, last_year, read, read_today, rights, this_year, today,
};
use crate::support::key;

#[test]
fn the_latest_reading_asked_for_is_the_one_that_runs() {
    let mut h = read_today();

    h.run(rights(5)).unwrap();

    assert_eq!(latest(&h), Some(last_year()));
}

#[test]
fn closing_the_popup_keeps_its_reading_going() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();

    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert_eq!(latest(&h), Some(this_year()));
}

#[test]
fn glancing_at_a_period_already_read_keeps_the_reading_going() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();
    h.run(vec![read(last_three_months())]).unwrap();

    h.run(vec![key(KeyCode::Left)]).unwrap();

    assert_eq!(count(&h.screen(), "queued"), Some(8), "{}", h.screen());
    assert_eq!(latest(&h), Some(this_year()));
}

#[test]
fn coming_back_to_a_reading_in_flight_makes_it_the_latest_again() {
    let mut h = read_today();
    h.run(rights(4)).unwrap();
    h.run(rights(1)).unwrap();

    h.run(vec![key(KeyCode::Left)]).unwrap();

    assert_eq!(latest(&h), Some(this_year()));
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

    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn a_reading_is_the_latest_before_it_is_asked_for() {
    let mut h = read_today();
    let shown = Arc::clone(&h.app.health_latest);
    let mut asked = Vec::new();

    run(
        &mut h.terminal,
        &mut h.app,
        rights(4).into_iter(),
        &h.opener,
        |request| {
            if let Request::Health(key) = request {
                asked.push((key, shown.lock().unwrap().clone()));
            }
        },
    )
    .unwrap();

    assert_eq!(asked.len(), 4);
    assert_eq!(asked[0].1.as_ref(), Some(&asked[0].0));
    assert_eq!(asked[1].1.as_ref(), Some(&asked[1].0));
    assert_eq!(asked[2].1.as_ref(), Some(&asked[2].0));
    assert_eq!(asked[3].1.as_ref(), Some(&asked[3].0));
}

fn latest(h: &crate::support::Harness) -> Option<HealthKey> {
    h.app.health_latest.lock().unwrap().clone()
}

fn abandoned(key: HealthKey) -> std::io::Result<Input> {
    Ok(Input::Health(key, News::Abandoned))
}
