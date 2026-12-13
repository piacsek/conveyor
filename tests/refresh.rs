use std::sync::mpsc;
use std::time::{Duration, Instant};

use conveyor::app::{Input, Stage};
use conveyor::model::prs::Prs;
use conveyor::refresh::{Ask, Pages, Schedule, Wake, spawn, spawn_each, wait};
use conveyor::sources::failure::Failure;

#[test]
fn a_burst_of_refresh_signals_wakes_the_fetcher_once() {
    let (tx, rx) = mpsc::channel::<Ask>();
    tx.send(Ask::Watch(0)).unwrap();
    tx.send(Ask::Watch(0)).unwrap();
    tx.send(Ask::Watch(0)).unwrap();

    assert_eq!(wait(&rx, Duration::from_secs(1)), asked(0));
    assert!(rx.try_recv().is_err());
}

#[test]
fn the_last_tab_of_a_burst_is_the_one_fetched() {
    let (tx, rx) = mpsc::channel::<Ask>();
    tx.send(Ask::Watch(1)).unwrap();
    tx.send(Ask::Watch(2)).unwrap();

    assert_eq!(wait(&rx, Duration::from_secs(1)), asked(2));
}

#[test]
fn the_interval_wakes_the_fetcher_without_a_signal() {
    let (_tx, rx) = mpsc::channel::<Ask>();
    let started = Instant::now();

    assert_eq!(wait(&rx, Duration::from_millis(10)), Wake::Due);
    assert!(started.elapsed() >= Duration::from_millis(10));
}

#[test]
fn a_closed_channel_stops_the_fetcher() {
    let (tx, rx) = mpsc::channel::<Ask>();
    drop(tx);

    assert_eq!(wait(&rx, Duration::from_secs(1)), Wake::Closed);
}

#[test]
fn refreshes_asked_during_a_fetch_cost_one_more_fetch() {
    let (inputs_tx, inputs) = mpsc::channel();
    let (release_tx, release) = mpsc::channel::<()>();
    let refresh = spawn(
        Stage::Prs,
        Duration::from_secs(60),
        1,
        inputs_tx,
        move |_| {
            release.recv().unwrap();
            Err("done".to_string().into())
        },
    );
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };

    assert!(matches!(next(), Input::Fetching(Stage::Prs, 0)));
    refresh.send(Ask::Watch(0)).unwrap();
    refresh.send(Ask::Watch(0)).unwrap();
    refresh.send(Ask::Watch(0)).unwrap();
    release_tx.send(()).unwrap();
    assert!(matches!(next(), Input::Data(Stage::Prs, 0, _)));
    assert!(matches!(next(), Input::Fetching(Stage::Prs, 0)));
    release_tx.send(()).unwrap();
    assert!(matches!(next(), Input::Data(Stage::Prs, 0, _)));
    assert!(inputs.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_sweep_of_two_fetches_both_tabs_at_start_and_again_after_the_interval() {
    let (inputs_tx, inputs) = mpsc::channel();
    let _refresh = spawn(Stage::Prs, Duration::from_secs(1), 2, inputs_tx, |tab| {
        Err(format!("tab {tab}").into())
    });
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };

    assert_eq!(next(), Input::Fetching(Stage::Prs, 0));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 0, Err("tab 0".to_string().into()))
    );
    assert_eq!(next(), Input::Fetching(Stage::Prs, 1));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 1, Err("tab 1".to_string().into()))
    );
    assert_eq!(next(), Input::Fetching(Stage::Prs, 0));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 0, Err("tab 0".to_string().into()))
    );
    assert_eq!(next(), Input::Fetching(Stage::Prs, 1));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 1, Err("tab 1".to_string().into()))
    );
}

#[test]
fn a_sweep_of_one_fetches_the_first_tab_only() {
    let (inputs_tx, inputs) = mpsc::channel();
    let _refresh = spawn(Stage::Prs, Duration::from_secs(60), 1, inputs_tx, |tab| {
        Err(format!("tab {tab}").into())
    });
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };

    assert_eq!(next(), Input::Fetching(Stage::Prs, 0));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 0, Err("tab 0".to_string().into()))
    );
    assert!(inputs.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_request_between_sweeps_fetches_its_tab_only() {
    let (inputs_tx, inputs) = mpsc::channel();
    let refresh = spawn(Stage::Prs, Duration::from_secs(60), 2, inputs_tx, |tab| {
        Err(format!("tab {tab}").into())
    });
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };
    next();
    next();
    next();
    next();

    refresh.send(Ask::Watch(1)).unwrap();

    assert_eq!(next(), Input::Fetching(Stage::Prs, 1));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 1, Err("tab 1".to_string().into()))
    );
    assert!(inputs.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_request_during_a_sweep_is_fetched_before_the_tabs_the_sweep_has_left() {
    let (inputs_tx, inputs) = mpsc::channel();
    let (release_tx, release) = mpsc::channel::<()>();
    let refresh = spawn(
        Stage::Prs,
        Duration::from_secs(60),
        3,
        inputs_tx,
        move |_| {
            release.recv().unwrap();
            Err("done".to_string().into())
        },
    );
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };

    assert_eq!(next(), Input::Fetching(Stage::Prs, 0));
    refresh.send(Ask::Watch(2)).unwrap();
    release_tx.send(()).unwrap();
    assert!(matches!(next(), Input::Data(Stage::Prs, 0, _)));
    assert_eq!(next(), Input::Fetching(Stage::Prs, 2));
    release_tx.send(()).unwrap();
    assert!(matches!(next(), Input::Data(Stage::Prs, 2, _)));
    assert_eq!(next(), Input::Fetching(Stage::Prs, 1));
    release_tx.send(()).unwrap();
    assert!(matches!(next(), Input::Data(Stage::Prs, 1, _)));
    assert!(inputs.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_request_between_sweeps_leaves_the_deadline_where_it_was() {
    let start = Instant::now();
    let mut schedule = swept(2, start);

    assert_eq!(schedule.next(asked(1), start + secs(1)), Some(1));
    schedule.fetched(start + secs(1));

    assert_eq!(schedule.timeout(start + secs(1)), Some(secs(1)));
}

#[test]
fn the_sweep_after_a_request_starts_with_the_asked_tab() {
    let start = Instant::now();
    let mut schedule = swept(2, start);
    schedule.next(asked(1), start + secs(1));
    schedule.fetched(start + secs(1));

    assert_eq!(schedule.next(Wake::Due, start + secs(2)), Some(1));
    schedule.fetched(start + secs(2));
    assert_eq!(schedule.next(Wake::Due, start + secs(2)), Some(0));
}

#[test]
fn a_sweep_of_one_restarts_the_interval_after_a_request() {
    let start = Instant::now();
    let mut schedule = swept(1, start);

    assert_eq!(schedule.next(asked(0), start + secs(1)), Some(0));
    schedule.fetched(start + secs(1));

    assert_eq!(schedule.timeout(start + secs(1)), Some(secs(2)));
}

#[test]
fn after_a_request_during_a_sweep_the_next_tab_of_the_sweep_goes_before_any_other_request() {
    let start = Instant::now();
    let mut schedule = Schedule::new(3, secs(60), start);
    schedule.next(Wake::Due, start);
    schedule.fetched(start);

    assert_eq!(schedule.next(asked(0), start), Some(0));
    schedule.fetched(start);

    assert_eq!(schedule.timeout(start), None);
    assert_eq!(schedule.next(Wake::Due, start), Some(1));
}

#[test]
fn a_request_after_the_deadline_starts_the_sweep_it_leads() {
    let start = Instant::now();
    let mut schedule = swept(2, start);

    assert_eq!(schedule.next(asked(1), start + secs(3)), Some(1));
    schedule.fetched(start + secs(3));

    assert_eq!(schedule.timeout(start + secs(3)), None);
    assert_eq!(schedule.next(Wake::Due, start + secs(3)), Some(0));
}

#[test]
fn a_sweep_of_one_serves_every_request_back_to_back() {
    let start = Instant::now();
    let mut schedule = swept(1, start);
    schedule.next(asked(0), start + secs(1));
    schedule.fetched(start + secs(1));

    assert_eq!(schedule.timeout(start + secs(1)), Some(secs(2)));
    assert_eq!(schedule.next(asked(0), start + secs(1)), Some(0));
}

#[test]
fn a_sweep_started_by_the_deadline_still_takes_a_request_before_its_next_tab() {
    let start = Instant::now();
    let mut schedule = swept(3, start);

    assert_eq!(schedule.next(Wake::Due, start + secs(2)), Some(0));
    schedule.fetched(start + secs(2));

    assert_eq!(schedule.timeout(start + secs(2)), Some(Duration::ZERO));
}

#[test]
fn a_closed_channel_ends_the_schedule() {
    let start = Instant::now();
    let mut schedule = swept(2, start);

    assert_eq!(schedule.next(Wake::Closed, start), None);
}

#[test]
fn a_refresh_naming_a_tab_fetches_that_tab_and_the_result_carries_it() {
    let (inputs_tx, inputs) = mpsc::channel();
    let refresh = spawn(Stage::Prs, Duration::from_secs(60), 1, inputs_tx, |tab| {
        Err(format!("tab {tab}").into())
    });
    let next = || {
        inputs
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
    };
    next();
    next();

    refresh.send(Ask::Watch(1)).unwrap();

    assert_eq!(next(), Input::Fetching(Stage::Prs, 1));
    assert_eq!(
        next(),
        Input::Data(Stage::Prs, 1, Err("tab 1".to_string().into()))
    );
}

#[test]
fn a_crashed_fetch_comes_back_as_the_columns_error_and_the_next_refresh_fetches() {
    let (inputs_tx, inputs) = mpsc::channel();
    let mut fetches = 0;
    let refresh = spawn(Stage::Queue, secs(60), 1, inputs_tx, move |_| {
        fetches += 1;
        if fetches == 1 {
            panic!("boom");
        }
        Err("fetched again".to_string().into())
    });
    let next = || inputs.recv_timeout(secs(5)).unwrap().unwrap();

    assert_eq!(next(), Input::Fetching(Stage::Queue, 0));
    assert_eq!(
        next(),
        Input::Data(Stage::Queue, 0, Err(Failure::crashed(&"boom")))
    );

    refresh.send(Ask::Watch(0)).unwrap();

    assert_eq!(next(), Input::Fetching(Stage::Queue, 0));
    assert_eq!(
        next(),
        Input::Data(Stage::Queue, 0, Err("fetched again".to_string().into()))
    );
}

#[test]
fn no_profile_aborts_on_a_panic_so_a_crash_stays_catchable() {
    let manifest: toml::Table = include_str!("../Cargo.toml").parse().unwrap();
    let profiles = manifest.get("profile").and_then(toml::Value::as_table);
    let aborting: Vec<&String> = profiles
        .into_iter()
        .flatten()
        .filter(|(_, profile)| profile.get("panic").and_then(toml::Value::as_str) == Some("abort"))
        .map(|(name, _)| name)
        .collect();

    assert!(aborting.is_empty(), "{aborting:?}");
}

#[test]
fn each_tab_of_spawn_each_fetches_on_its_own_interval() {
    let (inputs_tx, inputs) = mpsc::channel();
    let _refresh = spawn_each(Stage::Builds, vec![secs(60), secs(1)], inputs_tx, |tab| {
        move || Err(format!("tab {tab}").into())
    });

    let until = Instant::now() + Duration::from_millis(2500);
    let fetched: Vec<usize> = std::iter::from_fn(|| {
        inputs
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .ok()
    })
    .filter_map(|input| match input.unwrap() {
        Input::Data(Stage::Builds, tab, _) => Some(tab),
        _ => None,
    })
    .collect();

    assert_eq!(fetched.iter().filter(|tab| **tab == 0).count(), 1);
    assert!(
        fetched.iter().filter(|tab| **tab == 1).count() >= 2,
        "{fetched:?}"
    );
}

#[test]
fn a_refresh_asked_of_spawn_each_fetches_that_tab_only() {
    let (inputs_tx, inputs) = mpsc::channel();
    let refresh = spawn_each(Stage::Builds, vec![secs(60), secs(60)], inputs_tx, |tab| {
        move || Err(format!("tab {tab}").into())
    });
    let next = || inputs.recv_timeout(secs(5)).unwrap().unwrap();
    let _first_sweep = [next(), next(), next(), next()];

    refresh.send(Ask::Watch(1)).unwrap();

    assert_eq!(next(), Input::Fetching(Stage::Builds, 1));
    assert_eq!(
        next(),
        Input::Data(Stage::Builds, 1, Err("tab 1".to_string().into()))
    );
    assert!(inputs.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn an_interval_past_the_end_of_time_never_falls_due() {
    let start = Instant::now();
    let mut schedule = Schedule::new(1, Duration::from_secs(u64::MAX), start);

    assert_eq!(schedule.next(Wake::Due, start), Some(0));
    schedule.fetched(start);

    assert_eq!(schedule.timeout(start), Some(Duration::MAX));
}

#[test]
fn a_one_off_ask_in_a_burst_is_kept_beside_the_watched_tab() {
    let (tx, rx) = mpsc::channel::<Ask>();
    tx.send(Ask::Once(0)).unwrap();
    tx.send(Ask::Watch(1)).unwrap();

    assert_eq!(
        wait(&rx, Duration::from_secs(1)),
        Wake::Asked {
            watch: Some(1),
            once: vec![0],
        }
    );
}

#[test]
fn a_one_off_ask_fetches_its_tab_and_the_interval_keeps_the_watched_one() {
    let start = Instant::now();
    let mut schedule = swept(1, start);
    schedule.next(asked(1), start);
    schedule.fetched(start);

    assert_eq!(schedule.next(once(0), start + secs(1)), Some(0));
    schedule.fetched(start + secs(1));

    assert_eq!(schedule.timeout(start + secs(1)), Some(secs(1)));
    assert_eq!(schedule.next(Wake::Due, start + secs(2)), Some(1));
}

#[test]
fn a_one_off_ask_beside_a_watched_ask_fetches_both_and_keeps_watching_the_watched_one() {
    let start = Instant::now();
    let mut schedule = swept(1, start);
    let burst = Wake::Asked {
        watch: Some(1),
        once: vec![0],
    };

    assert_eq!(schedule.next(burst, start + secs(1)), Some(1));
    schedule.fetched(start + secs(1));
    assert_eq!(schedule.timeout(start + secs(1)), None);
    assert_eq!(schedule.next(Wake::Due, start + secs(1)), Some(0));
    schedule.fetched(start + secs(1));
    assert_eq!(schedule.next(Wake::Due, start + secs(3)), Some(1));
}

#[test]
fn every_tab_starts_at_one_page() {
    let pages = Pages::new(2);

    assert_eq!(pages.start(0), 1);
    assert_eq!(pages.start(1), 1);
}

#[test]
fn an_ask_for_more_makes_the_next_fetch_read_one_page_more() {
    let pages = Pages::new(1);

    assert!(pages.ask(0));

    assert_eq!(pages.start(0), 2);
}

#[test]
fn a_second_ask_before_the_page_loaded_asks_for_nothing() {
    let pages = Pages::new(1);
    assert!(pages.ask(0));

    assert!(!pages.ask(0));

    assert_eq!(pages.start(0), 2);
}

#[test]
fn a_page_that_loaded_is_read_again_by_every_refresh_and_opens_the_next_ask() {
    let pages = Pages::new(1);
    pages.ask(0);
    let read = pages.start(0);
    pages.finish(0, read, &loaded(read));

    assert_eq!(pages.start(0), 2);
    assert!(pages.ask(0));
    assert_eq!(pages.start(0), 3);
}

#[test]
fn a_failed_new_page_is_dropped_so_a_refresh_reads_what_loaded_and_the_next_move_asks_again() {
    let pages = Pages::new(1);
    pages.ask(0);
    let read = pages.start(0);

    pages.finish(0, read, &failed());

    assert_eq!(pages.start(0), 1);
    assert!(pages.ask(0));
}

#[test]
fn a_refresh_that_fails_while_an_ask_waits_keeps_the_ask() {
    let pages = Pages::new(1);
    let refresh = pages.start(0);
    pages.ask(0);

    pages.finish(0, refresh, &failed());

    assert_eq!(pages.start(0), 2);
}

#[test]
fn a_refresh_that_lands_while_an_ask_waits_keeps_the_ask() {
    let pages = Pages::new(1);
    let refresh = pages.start(0);
    pages.ask(0);

    pages.finish(0, refresh, &loaded(refresh));

    assert_eq!(pages.start(0), 2);
    assert!(!pages.ask(0));
}

#[test]
fn a_refresh_whose_later_page_failed_keeps_reading_every_page() {
    let pages = Pages::new(1);
    pages.ask(0);
    pages.finish(0, pages.start(0), &loaded(2));

    pages.finish(0, 2, &partly(1));

    assert_eq!(pages.start(0), 2);
    assert!(pages.ask(0));
    assert_eq!(pages.start(0), 3);
}

#[test]
fn a_new_page_whose_read_failed_on_an_earlier_page_is_put_back() {
    let pages = Pages::new(1);
    pages.ask(0);
    pages.finish(0, pages.start(0), &loaded(2));
    pages.ask(0);

    pages.finish(0, pages.start(0), &partly(1));

    assert_eq!(pages.start(0), 2);
    assert!(pages.ask(0));
}

#[test]
fn a_tab_that_shrank_to_fewer_pages_wants_only_those() {
    let pages = Pages::new(1);
    pages.ask(0);
    pages.finish(0, pages.start(0), &loaded(2));
    pages.ask(0);
    pages.finish(0, pages.start(0), &loaded(3));

    pages.finish(0, pages.start(0), &loaded(1));

    assert_eq!(pages.start(0), 1);
}

#[test]
fn an_ask_made_while_a_refresh_failed_on_a_later_page_still_reads_its_page() {
    let pages = Pages::new(1);
    pages.ask(0);
    pages.finish(0, pages.start(0), &loaded(2));
    let refresh = pages.start(0);
    pages.ask(0);

    pages.finish(0, refresh, &partly(1));

    assert_eq!(pages.start(0), 3);
}

#[test]
fn each_tab_keeps_its_own_pages() {
    let pages = Pages::new(2);

    pages.ask(1);

    assert_eq!(pages.start(0), 1);
    assert_eq!(pages.start(1), 2);
}

#[test]
fn a_tab_past_the_last_reads_one_page_and_asks_nothing() {
    let pages = Pages::new(1);

    assert!(!pages.ask(3));
    assert_eq!(pages.start(3), 1);
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn swept(tabs: usize, start: Instant) -> Schedule {
    let mut schedule = Schedule::new(tabs, secs(2), start);
    for _ in 0..tabs {
        schedule.next(Wake::Due, start);
        schedule.fetched(start);
    }
    schedule
}

fn asked(tab: usize) -> Wake {
    Wake::Asked {
        watch: Some(tab),
        once: Vec::new(),
    }
}

fn once(tab: usize) -> Wake {
    Wake::Asked {
        watch: None,
        once: vec![tab],
    }
}

fn loaded(pages: usize) -> Result<Prs, Failure> {
    Ok(Prs {
        pages,
        ..Prs::default()
    })
}

fn partly(pages: usize) -> Result<Prs, Failure> {
    Ok(Prs {
        pages,
        more: true,
        failure: Some("gh: HTTP 504".to_string().into()),
        ..Prs::default()
    })
}

fn failed() -> Result<Prs, Failure> {
    Err("gh: HTTP 504".to_string().into())
}
