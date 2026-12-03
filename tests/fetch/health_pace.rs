use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use conveyor::model::health::{Period, Pull, parse_page};
use conveyor::sources::demo;
use conveyor::sources::failure::{Failure, FailureKind};
use serde_json::Value;

use crate::health_fake::{
    HOLD, NETWORK_DOWN, NOW, Searches, at, eight_windows, fetch, midnight, page, total,
};

#[test]
fn four_windows_are_read_at_once() {
    let gh = eight_windows(|_| None).holding_until(5, HOLD);

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 8);
    assert_eq!(gh.peak(), 4);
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
fn a_page_cut_by_an_i_o_timeout_is_read_again() {
    assert_eq!(
        read_again_after(
            "Post \"https://api.github.com/graphql\": read tcp 10.0.0.2:50000->140.82.114.6:443: i/o timeout"
        ),
        2
    );
}

#[test]
fn a_page_cut_by_a_tls_handshake_timeout_is_read_again() {
    assert_eq!(
        read_again_after(
            "Post \"https://api.github.com/graphql\": net/http: TLS handshake timeout"
        ),
        2
    );
}

#[test]
fn a_page_cut_short_by_an_unexpected_eof_is_read_again() {
    assert_eq!(
        read_again_after("Post \"https://api.github.com/graphql\": unexpected EOF"),
        2
    );
}

#[test]
fn a_page_gh_answered_with_broken_json_is_not_read_again() {
    let gh = Searches::new(|_, _| {
        Err(Failure::from(
            "gh returned invalid JSON: EOF while parsing a value at line 1 column 0".to_string(),
        ))
    });

    let fetched = fetch(&gh, midnight(), None);

    assert!(fetched.result.is_err());
    assert_eq!(gh.queries().len(), 1);
}

#[test]
fn a_page_cut_by_a_stream_error_is_read_again() {
    assert_eq!(
        read_again_after("stream error: stream ID 3; INTERNAL_ERROR; received from peer"),
        2
    );
}

#[test]
fn a_page_cut_by_the_client_timeout_is_read_again() {
    assert_eq!(
        read_again_after(
            "Post \"https://api.github.com/graphql\": context deadline exceeded (Client.Timeout exceeded while awaiting headers)"
        ),
        2
    );
}

#[test]
fn pages_are_read_on_threads_named_for_the_health_read() {
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    fetch(&gh, midnight(), None);

    let threads = gh.threads.lock().unwrap().clone();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].as_deref(), Some("health page"));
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

fn read_again_after(message: &'static str) -> usize {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(Failure::said_by_gh(message.into())),
        _ => Ok(page(1, None, &[1])),
    });
    let _ = fetch(&gh, midnight(), None).result;
    gh.queries().len()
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
