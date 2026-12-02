use conveyor::app::{Mode, Request};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{asked, opened, read, read_today, this_week, today};
use crate::support::key;

#[test]
fn right_switches_to_this_week_and_asks_for_it() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Right)]).unwrap();

    assert_eq!(h.requests, vec![asked(this_week())]);
}

#[test]
fn left_goes_back_to_today_without_asking_again() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Right), key(KeyCode::Left)])
        .unwrap();

    assert_eq!(h.requests, vec![asked(this_week())]);
    assert!(h.screen().contains("queued 7"), "{}", h.screen());
}

#[test]
fn left_stops_at_today() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Left)]).unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
    assert!(h.screen().contains("queued 7"), "{}", h.screen());
}

#[test]
fn r_reads_the_period_again() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    assert_eq!(h.requests, vec![asked(today())]);
    assert!(
        h.screen().contains("reading pull requests…"),
        "{}",
        h.screen()
    );
}

#[test]
fn r_while_reading_asks_nothing_more() {
    let mut h = opened();
    h.requests.clear();

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
}

#[test]
fn esc_closes_the_popup() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
    assert!(!h.screen().contains("merge queue health"), "{}", h.screen());
}

#[test]
fn q_closes_the_popup_and_does_not_quit() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('q')), key(KeyCode::Char('j'))])
        .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn h_selects_the_bar_of_now_and_its_totals() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('h'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("Jan 15 08:00–09:00"), "{screen}");
    assert!(screen.contains("queued 0"), "{screen}");
}

#[test]
fn h_moves_back_a_bar_at_a_time() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Jan 15 06:00–07:00"), "{screen}");
    assert!(screen.contains("queued 3"), "{screen}");
    assert!(screen.contains("kicked 2"), "{screen}");
}

#[test]
fn l_stops_at_the_bar_of_now() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('h')), key(KeyCode::Char('l'))])
        .unwrap();

    assert!(h.screen().contains("Jan 15 08:00–09:00"), "{}", h.screen());
}

#[test]
fn esc_clears_the_bar_before_it_closes() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('h')), key(KeyCode::Esc)])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("merge queue health"), "{screen}");
    assert!(screen.contains("queued 7"), "{screen}");
}

#[test]
fn b_opens_the_pull_request_kicked_last_in_the_bar() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('b')),
    ])
    .unwrap();

    assert_eq!(
        h.opener.opened(),
        vec!["https://github.com/acme/webapp/pull/305".to_string()]
    );
}

#[test]
fn b_with_no_bar_opens_the_pull_request_kicked_last_in_the_period() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('b'))]).unwrap();

    assert_eq!(
        h.opener.opened(),
        vec!["https://github.com/acme/webapp/pull/302".to_string()]
    );
}

#[test]
fn b_where_nothing_was_kicked_says_so() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('h')), key(KeyCode::Char('b'))])
        .unwrap();

    assert!(h.opener.opened().is_empty());
    assert!(
        h.screen().contains("no pull request was kicked then"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_reading_of_this_week_waits_in_its_own_period() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Right),
        read(this_week()),
        key(KeyCode::Left),
    ])
    .unwrap();

    assert!(h.screen().contains("queued 7"), "{}", h.screen());
}

#[test]
fn b_while_reading_says_it_is_still_reading() {
    let mut h = opened();

    h.run(vec![key(KeyCode::Char('b'))]).unwrap();

    assert!(h.opener.opened().is_empty());
    assert!(
        h.screen()
            .contains("still reading the merge queue's history"),
        "{}",
        h.screen()
    );
}
