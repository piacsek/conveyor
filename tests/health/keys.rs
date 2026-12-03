use std::time::Duration;

use conveyor::app::{Input, Mode, News, Request};
use conveyor::model::health::{EventKind, Pull};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{asked, count, failed, midnight, opened, read, read_today, this_week, today};
use crate::support::{Harness, health_event, key};

#[test]
fn right_switches_to_this_week_and_asks_for_it() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Right)]).unwrap();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], asked(this_week()));
}

#[test]
fn left_goes_back_to_today_without_asking_again() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Right), key(KeyCode::Left)])
        .unwrap();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], asked(this_week()));
    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn left_stops_at_today() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Left)]).unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn r_reads_the_period_again() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Char('r'))]).unwrap();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], asked(today()));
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
    assert_eq!(count(&screen, "queued"), Some(0), "{screen}");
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
    assert_eq!(count(&screen, "queued"), Some(3), "{screen}");
    assert_eq!(count(&screen, "kicked"), Some(2), "{screen}");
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
    assert_eq!(count(&screen, "queued"), Some(7), "{screen}");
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
fn the_bar_of_an_add_kicked_after_it_counts_the_kick_and_b_opens_it() {
    let mut h = kicked_across_bars();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('b')),
    ])
    .unwrap();

    assert_eq!(count(&h.screen(), "kicked"), Some(1), "{}", h.screen());
    assert_eq!(
        h.opener.opened(),
        vec!["https://github.com/acme/webapp/pull/7".to_string()]
    );
}

#[test]
fn the_bar_of_the_kick_alone_counts_no_kick() {
    let mut h = kicked_across_bars();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('h')),
        key(KeyCode::Char('b')),
    ])
    .unwrap();

    assert_eq!(count(&h.screen(), "kicked"), Some(0), "{}", h.screen());
    assert!(h.opener.opened().is_empty());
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

    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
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

#[test]
fn a_bar_selected_before_the_popup_narrows_stays_on_the_chart() {
    let mut h = read_today();
    h.run(vec![key(KeyCode::Char('h'))]).unwrap();

    narrowed(&mut h);

    assert!(h.screen().contains("Jan 15 06:00–09:00"), "{}", h.screen());
}

#[test]
fn h_after_the_popup_narrows_moves_from_the_bar_still_on_the_chart() {
    let mut h = read_today();
    h.run(vec![key(KeyCode::Char('h'))]).unwrap();
    narrowed(&mut h);

    h.run(vec![key(KeyCode::Char('h'))]).unwrap();

    assert!(h.screen().contains("Jan 15 03:00–06:00"), "{}", h.screen());
}

#[test]
fn h_while_reading_again_selects_nothing() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('r')),
        key(KeyCode::Char('h')),
        key(KeyCode::Esc),
    ])
    .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn l_after_a_failed_reading_selects_nothing() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('r')),
        failed(today(), "HTTP 502"),
        key(KeyCode::Char('l')),
        key(KeyCode::Esc),
    ])
    .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn b_after_a_failed_reading_says_r_reads_it_again() {
    let mut h = opened();

    h.run(vec![failed(today(), "HTTP 502"), key(KeyCode::Char('b'))])
        .unwrap();

    assert!(
        h.screen()
            .contains("could not read the merge queue's history; r reads it again"),
        "{}",
        h.screen()
    );
}

#[test]
fn esc_after_r_on_a_selected_bar_closes_the_popup() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Char('h')),
        key(KeyCode::Char('r')),
        key(KeyCode::Esc),
    ])
    .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn esc_on_a_chart_too_narrow_to_show_its_bar_closes_the_popup() {
    let mut h = read_today();
    h.run(vec![key(KeyCode::Char('h'))]).unwrap();
    h.terminal.backend_mut().resize(7, 34);
    h.run(vec![Ok(Input::Resize)]).unwrap();

    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

fn narrowed(h: &mut Harness) {
    h.terminal.backend_mut().resize(27, 34);
    h.run(vec![Ok(Input::Resize)]).unwrap();
}

fn kicked_across_bars() -> Harness {
    let mut h = opened();
    h.run(vec![Ok(Input::Health(
        today(),
        News::Read(Ok(vec![Pull {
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
        }])),
    ))])
    .unwrap();
    h
}
