use conveyor::app::{Input, Request, Stage};
use conveyor::model::health::EventKind;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    enqueue, failing_pr, fetched_once, left, queued, reruns, status_answer, still_watching,
    two_tabs, watchable, watched,
};
use crate::support::{Harness, NOW, key, prs_in, tick_at};

#[test]
fn the_watched_tab_is_fetched_once_a_minute_while_another_tab_is_shown() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![key(KeyCode::Tab)]).unwrap();
    h.requests.clear();

    h.run(vec![tick_at(NOW + 59)]).unwrap();

    assert!(fetched_once(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![tick_at(NOW + 60), tick_at(NOW + 61)]).unwrap();

    let asked = fetched_once(&h);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0], 0);

    h.run(vec![tick_at(NOW + 120)]).unwrap();

    let asked = fetched_once(&h);
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0], 0);
    assert_eq!(asked[1], 0);
}

#[test]
fn the_watched_tab_on_screen_is_left_to_the_interval() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![tick_at(NOW + 60), tick_at(NOW + 120)]).unwrap();

    assert!(fetched_once(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn background_tabs_already_keep_the_watched_tab_fresh() {
    let mut h = Harness::with_config(160, 20, two_tabs(true));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![key(KeyCode::Tab)]).unwrap();

    h.run(vec![tick_at(NOW + 60), tick_at(NOW + 120)]).unwrap();

    assert!(fetched_once(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn a_switch_back_and_away_waits_a_full_minute_from_the_last_time_it_was_shown() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![key(KeyCode::Tab)]).unwrap();

    h.run(vec![
        tick_at(NOW + 50),
        key(KeyCode::Char('1')),
        tick_at(NOW + 100),
        key(KeyCode::Char('2')),
    ])
    .unwrap();
    h.requests.clear();

    h.run(vec![tick_at(NOW + 140)]).unwrap();

    assert!(fetched_once(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![tick_at(NOW + 160)]).unwrap();

    let asked = fetched_once(&h);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0], 0);
}

#[test]
fn the_watched_tab_judges_while_another_tab_is_shown() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![key(KeyCode::Tab)]).unwrap();

    h.run(vec![prs_in(0, vec![failing_pr(&[70])])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn another_tab_without_the_pull_request_does_not_end_its_watch() {
    let mut h = Harness::with_config(160, 20, two_tabs(true));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs_in(1, vec![watchable(4830, "Other")])])
        .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_watch_s_rerun_on_a_hidden_tab_refreshes_that_tab_once() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![
        key(KeyCode::Tab),
        prs_in(0, vec![failing_pr(&[70])]),
        crate::support::rerun_done(vec![(70, Ok(()))]),
    ])
    .unwrap();

    assert!(
        !h.requests.contains(&Request::Refresh(Stage::Prs, 0)),
        "{:?}",
        h.requests
    );
    assert!(
        h.requests.contains(&Request::RefreshOnce(Stage::Prs, 0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn an_already_merged_answer_on_a_hidden_tab_holds_u_back_there() {
    let mut h = Harness::with_config(160, 20, two_tabs(true));
    watched(&mut h, queued());
    h.run(vec![
        key(KeyCode::Tab),
        prs_in(0, vec![left(EventKind::Kicked, NOW + 60)]),
        status_answer(enqueue(), Err("gh: Pull request is already merged")),
        Ok(Input::Fetching(Stage::Prs, 1)),
        prs_in(1, vec![watchable(4830, "Other")]),
        key(KeyCode::Char('1')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(
        h.screen()
            .contains("u  update branch · waiting for My PRs to catch up with"),
        "{}",
        h.screen()
    );
}
