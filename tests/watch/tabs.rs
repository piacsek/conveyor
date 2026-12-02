use conveyor::app::{Request, Stage};
use conveyor::config::{Config, PrsTab};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{failing_pr, reruns, still_watching, watchable, watched};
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

    assert_eq!(fetched_once(&h), vec![0]);

    h.run(vec![tick_at(NOW + 120)]).unwrap();

    assert_eq!(fetched_once(&h), vec![0, 0]);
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

    assert_eq!(fetched_once(&h), vec![0]);
}

#[test]
fn the_watched_tab_judges_while_another_tab_is_shown() {
    let mut h = Harness::with_config(160, 20, two_tabs(false));
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![key(KeyCode::Tab)]).unwrap();

    h.run(vec![prs_in(0, vec![failing_pr(&[70])])]).unwrap();

    assert_eq!(reruns(&h), vec![vec![70]]);
}

#[test]
fn another_tab_without_the_pull_request_does_not_end_its_watch() {
    let mut h = Harness::with_config(160, 20, two_tabs(true));
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs_in(1, vec![watchable(4830, "Other")])])
        .unwrap();

    assert!(still_watching(&mut h));
}

fn fetched_once(h: &Harness) -> Vec<usize> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::RefreshOnce(Stage::Prs, tab) => Some(*tab),
            _ => None,
        })
        .collect()
}

fn two_tabs(background: bool) -> Config {
    let mut config = Config::default();
    config.prs.background_tabs = background;
    config.prs.tab = ["mine", "review"]
        .into_iter()
        .map(|name| PrsTab {
            name: name.to_string(),
            query: format!("is:pr {name}"),
            limit: None,
        })
        .collect();
    config
}
