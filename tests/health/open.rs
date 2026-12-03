use std::time::Duration;

use conveyor::app::{Input, News, Request, Stage};
use conveyor::config::{Config, Repo};
use conveyor::model::health::{EventKind, Pull};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{
    DAY, asked, count, failed, midnight, opened, progress, read, read_today, today, waiting,
};
use crate::support::{Harness, NOW, health_event, key, no_queue_in, queue, tick_at};

#[test]
fn capital_h_on_the_merge_queue_asks_for_today_of_its_repository() {
    let h = opened();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], asked(today()));
}

#[test]
fn the_popup_names_the_repository_and_shows_it_is_reading() {
    let h = opened();

    let screen = h.screen();
    assert!(
        screen.contains("merge queue health · acme/webapp"),
        "{screen}"
    );
    assert!(screen.contains("reading pull requests…"), "{screen}");
    assert!(screen.contains("░"), "{screen}");
}

#[test]
fn the_loading_state_counts_the_calls() {
    let mut h = opened();

    h.run(vec![progress(today(), 3, 14)]).unwrap();

    assert!(
        h.screen().contains("reading pull requests… 3/14"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_reading_waiting_for_the_rate_limit_says_so_with_its_count() {
    let mut h = opened();

    h.run(vec![waiting(today(), 46, 170)]).unwrap();

    assert!(
        h.screen()
            .contains("waiting for GitHub's rate limit… 46/170"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_reading_waiting_before_its_first_page_says_so() {
    let mut h = opened();

    h.run(vec![waiting(today(), 0, 1)]).unwrap();

    assert!(
        h.screen().contains("waiting for GitHub's rate limit…"),
        "{}",
        h.screen()
    );
}

#[test]
fn the_next_page_read_after_the_wait_says_reading_again() {
    let mut h = opened();

    h.run(vec![waiting(today(), 46, 170), progress(today(), 47, 170)])
        .unwrap();

    assert!(
        h.screen().contains("reading pull requests… 47/170"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_reading_shows_the_totals_of_the_period_as_a_tree() {
    let mut h = opened();

    h.run(vec![read(today())]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ queued                7  "), "{screen}");
    assert!(
        screen.contains("│ ├ merged              3   42.9%  "),
        "{screen}"
    );
    assert!(
        screen.contains("│ ├ kicked              3   42.9%  "),
        "{screen}"
    );
    assert!(
        screen.contains("│ └ removed otherwise   1   14.3%  "),
        "{screen}"
    );
    assert!(!screen.contains("still queued"), "{screen}");
}

#[test]
fn the_tree_reads_top_to_bottom() {
    let mut h = opened();

    h.run(vec![read(today())]).unwrap();

    let screen = h.screen();
    let lines: Vec<&str> = screen.lines().collect();
    let queued = lines
        .iter()
        .position(|line| line.contains("│ queued "))
        .unwrap();
    assert!(lines[queued + 1].contains("├ merged "), "{screen}");
    assert!(lines[queued + 2].contains("├ kicked "), "{screen}");
    assert!(
        lines[queued + 3].contains("└ removed otherwise "),
        "{screen}"
    );
}

#[test]
fn an_add_still_in_the_queue_closes_the_tree() {
    let mut h = opened();

    h.run(vec![Ok(Input::Health(
        today(),
        News::Read(Ok(vec![
            Pull {
                number: 7,
                events: vec![
                    health_event(midnight() + Duration::from_secs(3600), EventKind::Queued),
                    health_event(midnight() + Duration::from_secs(7200), EventKind::Removed),
                ],
                ..Default::default()
            },
            Pull {
                number: 8,
                open: true,
                events: vec![health_event(
                    midnight() + Duration::from_secs(7200),
                    EventKind::Queued,
                )],
                ..Default::default()
            },
        ])),
    ))])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("│ ├ removed otherwise   1   50.0%  "),
        "{screen}"
    );
    assert!(
        screen.contains("│ └ still queued        1   50.0%  "),
        "{screen}"
    );
}

#[test]
fn a_span_with_nothing_still_queued_draws_four_rows() {
    let mut h = opened();

    h.run(vec![Ok(Input::Health(
        today(),
        News::Read(Ok(vec![Pull {
            number: 7,
            events: vec![
                health_event(midnight() + Duration::from_secs(3600), EventKind::Queued),
                health_event(midnight() + Duration::from_secs(7200), EventKind::Removed),
            ],
            ..Default::default()
        }])),
    ))])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("│ └ removed otherwise   1   100.0%  "),
        "{screen}"
    );
    assert!(!screen.contains("still queued"), "{screen}");
}

#[test]
fn nothing_queued_shows_a_dash_for_each_percentage() {
    let mut h = opened();

    h.run(vec![Ok(Input::Health(today(), News::Read(Ok(Vec::new()))))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ queued                0  "), "{screen}");
    assert!(
        screen.contains("│ ├ merged              0   –  "),
        "{screen}"
    );
    assert!(
        screen.contains("│ ├ kicked              0   –  "),
        "{screen}"
    );
    assert!(
        screen.contains("│ └ removed otherwise   0   –  "),
        "{screen}"
    );
}

#[test]
fn a_failed_reading_says_why() {
    let mut h = opened();

    h.run(vec![failed(today(), "HTTP 502")]).unwrap();

    assert!(
        h.screen().contains("could not read: HTTP 502"),
        "{}",
        h.screen()
    );
}

#[test]
fn reopening_shows_the_last_reading_without_asking_again() {
    let mut h = read_today();

    h.run(vec![key(KeyCode::Esc), key(KeyCode::Char('H'))])
        .unwrap();

    assert_eq!(h.requests, Vec::<Request>::new());
    assert_eq!(count(&h.screen(), "queued"), Some(7), "{}", h.screen());
}

#[test]
fn capital_h_outside_the_merge_queue_says_where_it_opens() {
    let mut h = Harness::with_size(120, 34);

    h.run(vec![key(KeyCode::Char('H'))]).unwrap();

    assert!(h.requests.is_empty());
    assert!(
        h.screen().contains("H opens from the Merge queue column"),
        "{}",
        h.screen()
    );
}

#[test]
fn capital_h_on_a_repository_without_a_merge_queue_says_so() {
    let mut h = Harness::with_size(120, 34);

    h.run(vec![
        no_queue_in(0, "acme/docs"),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
    ])
    .unwrap();

    assert!(h.requests.is_empty());
    assert!(
        h.screen().contains("acme/docs has no merge queue"),
        "{}",
        h.screen()
    );
}

#[test]
fn before_the_first_answer_the_configured_repository_is_read() {
    let config = Config {
        repo: vec![Repo {
            name: "acme/monorepo".to_string(),
            ..Repo::default()
        }],
        ..Config::default()
    };
    let mut h = Harness::with_config(120, 34, config);

    h.run(vec![key(KeyCode::Char('l')), key(KeyCode::Char('H'))])
        .unwrap();

    assert_eq!(
        h.requests,
        vec![asked(conveyor::app::HealthKey {
            repo: "acme/monorepo".to_string(),
            ..today()
        })]
    );
}

#[test]
fn with_no_repository_and_no_answer_the_queue_has_not_loaded() {
    let mut h = Harness::with_size(120, 34);

    h.run(vec![key(KeyCode::Char('l')), key(KeyCode::Char('H'))])
        .unwrap();

    assert!(h.requests.is_empty());
    assert!(
        h.screen().contains("the merge queue has not loaded yet"),
        "{}",
        h.screen()
    );
}

#[test]
fn the_reading_of_another_tab_lands_under_its_own_repository() {
    let mut h = opened();

    h.run(vec![
        queue(vec![]),
        read(conveyor::app::HealthKey {
            repo: "acme/other".to_string(),
            ..today()
        }),
    ])
    .unwrap();

    assert!(
        h.screen().contains("reading pull requests…"),
        "{}",
        h.screen()
    );
    assert_eq!(h.app.focus, Stage::Queue);
}

#[test]
fn reading_a_new_day_drops_the_reading_of_the_day_before() {
    let mut h = read_today();

    h.run(vec![
        key(KeyCode::Esc),
        tick_at(NOW + DAY),
        key(KeyCode::Char('H')),
    ])
    .unwrap();

    assert!(!h.app.health.contains_key(&today()));
}
