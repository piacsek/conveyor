use std::sync::atomic::Ordering;

use conveyor::app::{Mode, Request};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{count, last_year, opened, read, read_today, rights, today};
use crate::support::{Harness, entry, key, queue};

const QUESTION: &str = "y/n: re-read today from GitHub, dropping its cached months?";

#[test]
fn the_hint_line_shows_r_for_re_read() {
    let h = read_today();

    assert!(h.screen().contains("R re-read"), "{}", h.screen());
}

#[test]
fn capital_r_asks_before_dropping_the_cached_months() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('R'))]).unwrap();

    assert!(h.screen().contains(QUESTION), "{}", h.screen());
    assert_eq!(h.requests, Vec::<Request>::new());
}

#[test]
fn a_narrow_popup_never_cuts_the_keys_of_the_question() {
    let mut h = Harness::with_size(30, 34);
    h.run(vec![
        queue(vec![entry(1, 12, "alice", "Retry webhooks")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
        read(today()),
        key(KeyCode::Char('R')),
    ])
    .unwrap();

    assert!(h.screen().contains("y/n:"), "{}", h.screen());
}

#[test]
fn capital_r_names_the_period_on_screen() {
    let mut h = read_today();
    h.run(rights(5)).unwrap();
    h.run(vec![read(last_year())]).unwrap();

    h.run(vec![key(KeyCode::Char('R'))]).unwrap();

    assert!(
        h.screen()
            .contains("y/n: re-read last year from GitHub, dropping its cached months?"),
        "{}",
        h.screen()
    );
}

#[test]
fn y_drops_the_months_and_reads_the_period_whole() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('R')), key(KeyCode::Char('y'))])
        .unwrap();

    assert_eq!(h.requests, vec![Request::RereadHealth(today())]);
    assert!(
        h.screen().contains("reading pull requests…"),
        "{}",
        h.screen()
    );
    assert!(!h.screen().contains(QUESTION), "{}", h.screen());
}

#[test]
fn any_other_key_cancels_and_does_nothing_else() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('R')), key(KeyCode::Right)])
        .unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
    assert!(!h.screen().contains(QUESTION), "{}", h.screen());
    assert!(h.screen().contains("R re-read"), "{}", h.screen());
    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn esc_cancels_the_question_and_keeps_the_popup() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('R')), key(KeyCode::Esc)])
        .unwrap();

    assert!(matches!(h.app.mode, Mode::Health(_)));
    assert!(!h.screen().contains(QUESTION), "{}", h.screen());
}

#[test]
fn capital_r_while_reading_asks_nothing() {
    let mut h = opened();
    h.requests.clear();

    h.run(vec![key(KeyCode::Char('R')), key(KeyCode::Char('y'))])
        .unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
    assert!(!h.screen().contains(QUESTION), "{}", h.screen());
}

#[test]
fn every_read_asked_for_is_counted_for_the_worker() {
    let mut h = read_today();
    let before = h.app.health_asked.load(Ordering::SeqCst);

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    assert_eq!(h.app.health_asked.load(Ordering::SeqCst), before + 1);
}
