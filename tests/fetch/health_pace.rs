use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Utc};
use conveyor::model::health::{Period, Pull, parse_page};
use conveyor::sources::demo;
use conveyor::sources::failure::{Failure, FailureKind};
use conveyor::sources::health::Progress;
use serde_json::Value;

use crate::health_fake::{NOW, Searches, at, fetch, fetch_while, midnight, page};

const HOLD: Duration = Duration::from_millis(250);
const BRIEF: Duration = Duration::from_millis(50);
const NETWORK_DOWN: &str =
    "Post \"https://api.github.com/graphql\": dial tcp 140.82.114.6:443: connect: network is down";
const RATE_LIMITED: &str = "GraphQL: API rate limit exceeded for user ID 1.";

#[test]
fn four_windows_are_read_at_once() {
    let gh = eight_windows(|_| None).holding_until(5, HOLD);

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 8);
    assert_eq!(gh.peak(), 4);
}

#[test]
fn the_pages_read_count_up_by_one_and_never_pass_the_total() {
    let gh = eight_windows(|_| None);

    let progress = fetch(&gh, midnight(), None).progress;

    let read = read_steps(&progress);
    assert_eq!(read.len(), 15);
    assert!(read.windows(2).all(|pair| pair[1].0 == pair[0].0 + 1));
    assert!(read.iter().all(|(done, total)| done <= total));
    assert_eq!(read.last(), Some(&(15, 15)));
}

#[test]
fn a_rate_limited_page_waits_a_minute_then_the_read_goes_one_page_at_a_time() {
    let gh = eight_windows(|call| (call == 1).then(|| Failure::said_by_gh(RATE_LIMITED.into())))
        .holding_until(2, BRIEF);

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 8);
    assert_eq!(gh.peak(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
    assert_eq!(fetched.progress[0], Progress::Waiting);
    assert_eq!(gh.queries().len(), 16);
}

#[test]
fn the_pages_still_in_flight_when_the_rate_limit_hits_keep_it_on_screen() {
    let calls = AtomicUsize::new(0);
    let limited = AtomicBool::new(false);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(page(1500, None, &[])),
        1 => {
            limited.store(true, Ordering::SeqCst);
            Err(Failure::said_by_gh(RATE_LIMITED.into()))
        }
        call => {
            let until = Instant::now() + HOLD;
            while !limited.load(Ordering::SeqCst) && Instant::now() < until {
                thread::yield_now();
            }
            Ok(page(1, None, &[u64::try_from(call).unwrap()]))
        }
    })
    .holding_until(2, HOLD);

    let progress = fetch(&gh, midnight(), None).progress;

    assert_eq!(progress.len(), 5);
    assert_eq!(progress[1], Progress::Waiting);
    assert_eq!(progress[2], Progress::Read(2, 3));
    assert_eq!(progress[3], Progress::Waiting);
    assert_eq!(progress[4], Progress::Read(3, 3));
}

#[test]
fn a_page_rate_limited_past_its_retries_fails_the_reading() {
    let gh = Searches::new(|_, _| Err(Failure::said_by_gh(RATE_LIMITED.into())));

    let fetched = fetch(&gh, midnight(), None);

    let failure = fetched.result.unwrap_err();
    assert_eq!(failure.kind(), FailureKind::RateLimited);
    assert_eq!(gh.queries().len(), 5);
    assert_eq!(
        total(&fetched.waits),
        Duration::from_secs(60 + 120 + 240 + 300)
    );
}

#[test]
fn a_page_lost_to_the_network_is_read_again_and_keeps_the_pages_already_read() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(
        move |_, after| match (after, calls.fetch_add(1, Ordering::SeqCst)) {
            (None, _) => Ok(page(150, Some("c1"), &[1])),
            (Some(_), 1) => Err(Failure::said_by_gh(NETWORK_DOWN.into())),
            (Some(_), _) => Ok(page(150, None, &[2])),
        },
    );

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 2);
    assert_eq!(pulls[0].number, 1);
    assert_eq!(pulls[1].number, 2);
    assert_eq!(gh.queries().len(), 3);
    assert_eq!(total(&fetched.waits), Duration::from_secs(2));
}

#[test]
fn a_server_error_is_read_again() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(Failure::said_by_gh(
            "HTTP 502: Bad Gateway (https://api.github.com/graphql)".into(),
        )),
        _ => Ok(page(1, None, &[1])),
    });

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 1);
    assert_eq!(gh.queries().len(), 2);
}

#[test]
fn a_call_past_its_deadline_is_read_again() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(Failure::timed_out("gh did not answer within 30s".into())),
        _ => Ok(page(1, None, &[1])),
    });

    let fetched = fetch(&gh, midnight(), None);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(gh.queries().len(), 2);
}

#[test]
fn a_page_lost_to_the_network_past_its_retries_fails_the_reading() {
    let gh = Searches::new(|_, _| Err(Failure::said_by_gh(NETWORK_DOWN.into())));

    let fetched = fetch(&gh, midnight(), None);

    assert_eq!(fetched.result.unwrap_err().to_string(), NETWORK_DOWN);
    assert_eq!(gh.queries().len(), 4);
    assert_eq!(total(&fetched.waits), Duration::from_secs(2 + 4 + 8));
}

#[test]
fn a_reading_with_a_newer_one_asked_for_stops_waiting_out_the_rate_limit() {
    let gh = Searches::new(|_, _| Err(Failure::said_by_gh(RATE_LIMITED.into())));

    let fetched = fetch_while(&gh, midnight(), None, &|| gh.queries().is_empty());

    assert_eq!(fetched.result, Ok(None));
    assert_eq!(gh.queries().len(), 1);
    assert!(total(&fetched.waits) <= Duration::from_secs(1));
}

#[test]
fn a_page_that_panics_fails_the_reading_instead_of_hanging_it() {
    let (done_tx, done) = mpsc::channel();
    thread::spawn(move || {
        let gh = Searches::new(|_, _| panic!("boom"));
        let _ = done_tx.send(fetch(&gh, midnight(), None).result);
    });

    let result = done.recv_timeout(Duration::from_secs(5)).unwrap();

    assert_eq!(result.unwrap_err().kind(), FailureKind::Crashed);
}

#[test]
fn a_quarter_read_side_by_side_finds_what_one_search_read_to_its_end_finds() {
    let until = Period::Year.start(at(NOW), 0);
    let since = until - Duration::from_secs(92 * 86_400);
    let gh = Searches::new(|q, after| Ok(demo::health::search(at(NOW), q, after)));

    let pulls = fetch(&gh, since, Some(until)).result.unwrap().unwrap();

    let whole = whole_search(since, until);
    assert!(gh.queries().len() > 15);
    assert!(whole.len() > 1000);
    assert!(pulls == whole);
}

fn eight_windows(fails: impl Fn(usize) -> Option<Failure> + Send + Sync + 'static) -> Searches {
    let calls = AtomicUsize::new(0);
    Searches::new(move |_, _| {
        let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(failure) = fails(call) {
            return Err(failure);
        }
        let splits = if call > 1 && fails(1).is_some() { 8 } else { 7 };
        if call <= splits {
            Ok(page(1500, None, &[]))
        } else {
            Ok(page(1, None, &[u64::try_from(call).unwrap()]))
        }
    })
}

fn read_steps(progress: &[Progress]) -> Vec<(usize, usize)> {
    progress
        .iter()
        .filter_map(|step| match step {
            Progress::Read(done, total) => Some((*done, *total)),
            Progress::Waiting => None,
        })
        .collect()
}

fn total(waits: &[Duration]) -> Duration {
    waits.iter().sum()
}

fn whole_search(since: SystemTime, until: SystemTime) -> Vec<Pull> {
    let q = format!(
        "repo:acme/webapp is:pr updated:>={} created:<={}",
        stamp(since),
        stamp(until)
    );
    let mut pulls = BTreeMap::new();
    let mut after: Option<String> = None;
    loop {
        let value: Value = demo::health::search(at(NOW), &q, after.as_deref());
        let page = parse_page(&value).unwrap();
        pulls.extend(page.pulls.into_iter().map(|pull| (pull.number, pull)));
        match page.after {
            Some(cursor) => after = Some(cursor),
            None => return pulls.into_values().collect(),
        }
    }
}

fn stamp(at: SystemTime) -> String {
    DateTime::<Utc>::from(at)
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}
