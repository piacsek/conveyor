use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use conveyor::sources::failure::{Failure, FailureKind};
use conveyor::sources::health::Progress;

use crate::health_fake::{
    HOLD, MID, NETWORK_DOWN, RATE_LIMITED, SINCE, Searches, eight_windows, fetch, fetch_watching,
    midnight, newer, older, page, read, total, until_set, waiting,
};

#[test]
fn a_rate_limited_page_waits_a_minute_then_the_read_goes_one_page_at_a_time() {
    let gh = eight_windows(|call| (call == 1).then(limited)).holding_until(2, BRIEF);

    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    assert_eq!(pulls.len(), 8);
    assert_eq!(gh.peak(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
    assert_eq!(fetched.progress[0], waiting(0, 1));
    assert_eq!(gh.queries().len(), 16);
}

#[test]
fn the_pages_still_in_flight_when_the_rate_limit_hits_keep_it_on_screen() {
    let seen = Arc::new(AtomicBool::new(false));
    let waits = Arc::clone(&seen);
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(page(1500, None, &[])),
        1 => Err(limited()),
        call => {
            until_set(&waits);
            Ok(page(1, None, &[u64::try_from(call).unwrap()]))
        }
    })
    .holding_until(2, HOLD);

    let progress = watched(&gh, &seen).progress;

    assert_eq!(progress.len(), 4);
    assert_eq!(progress[0], read(1, 3));
    assert_eq!(progress[1], waiting(1, 3));
    assert_eq!(progress[2], waiting(2, 3));
    assert_eq!(progress[3], read(3, 3));
}

#[test]
fn nothing_goes_out_before_the_rate_limited_page_is_asked_again() {
    let seen = Arc::new(AtomicBool::new(false));
    let waits = Arc::clone(&seen);
    let newer_calls = AtomicUsize::new(0);
    let gh = Searches::new(move |q, after| {
        if q.ends_with(&format!(">={SINCE}")) {
            Ok(page(1500, None, &[]))
        } else if q.ends_with(&format!(">={MID}")) {
            match newer_calls.fetch_add(1, Ordering::SeqCst) {
                0 => Err(limited()),
                _ => Ok(page(1, None, &[1])),
            }
        } else if after.is_none() {
            until_set(&waits);
            Ok(page(150, Some("c1"), &[2]))
        } else {
            Ok(page(150, None, &[3]))
        }
    })
    .holding_until(2, HOLD);

    let fetched = watched(&gh, &seen);

    let asked = gh.asked.lock().unwrap().clone();
    assert_eq!(fetched.result.unwrap().unwrap().len(), 3);
    assert_eq!(asked.len(), 5);
    assert_eq!(asked[3], (newer(), None));
    assert_eq!(asked[4], (older(), Some("c1".to_string())));
}

#[test]
fn a_limit_that_fails_every_page_in_flight_is_waited_out_once() {
    let gh = two_windows(1).holding_until(2, HOLD);

    let fetched = fetch(&gh, midnight(), None);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 2);
    assert_eq!(gh.queries().len(), 5);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
}

#[test]
fn the_pages_in_flight_share_one_ladder_of_waits() {
    let gh = two_windows(usize::MAX).holding_until(2, HOLD);

    let fetched = fetch(&gh, midnight(), None);

    assert_eq!(fetched.result.unwrap_err().kind(), FailureKind::RateLimited);
    assert_eq!(gh.queries().len(), 7);
    assert_eq!(
        total(&fetched.waits),
        Duration::from_secs(60 + 120 + 240 + 300)
    );
}

#[test]
fn a_second_limit_in_the_same_reading_waits_longer() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(
        move |_, after| match (after, calls.fetch_add(1, Ordering::SeqCst)) {
            (_, 0) | (_, 2) => Err(limited()),
            (None, _) => Ok(page(250, Some("c1"), &[1])),
            (Some("c1"), _) => Ok(page(250, Some("c2"), &[2])),
            (Some(_), _) => Ok(page(250, None, &[3])),
        },
    );

    let fetched = fetch(&gh, midnight(), None);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 3);
    assert_eq!(gh.queries().len(), 5);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60 + 120));
}

#[test]
fn a_rate_limited_page_lost_to_the_network_on_its_retry_no_longer_says_waiting() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(limited()),
        1 => Err(Failure::said_by_gh(NETWORK_DOWN.into())),
        _ => Ok(page(1, None, &[1])),
    });

    let progress = fetch(&gh, midnight(), None).progress;

    assert_eq!(progress.len(), 3);
    assert_eq!(progress[0], waiting(0, 1));
    assert_eq!(progress[1], read(0, 1));
    assert_eq!(progress[2], read(1, 1));
}

#[test]
fn a_page_rate_limited_past_its_retries_fails_the_reading() {
    let gh = Searches::new(|_, _| Err(limited()));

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
fn a_reading_with_a_newer_one_asked_for_stops_waiting_out_the_rate_limit() {
    let gh = Searches::new(|_, _| Err(limited()));
    let waited = AtomicBool::new(false);

    let fetched = fetch_watching(
        &gh,
        midnight(),
        None,
        &|| !waited.load(Ordering::SeqCst),
        &|_| waited.store(true, Ordering::SeqCst),
        &|_| {},
    );

    assert_eq!(fetched.result, Ok(None));
    assert_eq!(gh.queries().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(1));
}

const BRIEF: Duration = Duration::from_millis(50);

fn limited() -> Failure {
    Failure::said_by_gh(RATE_LIMITED.into())
}

fn two_windows(limited_calls: usize) -> Searches {
    let newer_calls = AtomicUsize::new(0);
    let older_calls = AtomicUsize::new(0);
    Searches::new(move |q, _| {
        let calls = if q.ends_with(&format!(">={SINCE}")) {
            return Ok(page(1500, None, &[]));
        } else if q.ends_with(&format!(">={MID}")) {
            &newer_calls
        } else {
            &older_calls
        };
        if calls.fetch_add(1, Ordering::SeqCst) < limited_calls {
            Err(limited())
        } else {
            Ok(page(1, None, &[u64::try_from(q.len()).unwrap()]))
        }
    })
}

fn watched(gh: &Searches, seen: &AtomicBool) -> crate::health_fake::Fetched {
    fetch_watching(
        gh,
        midnight(),
        None,
        &|| true,
        &|_| {},
        &|step: Progress| {
            if step.waiting {
                seen.store(true, Ordering::SeqCst);
            }
        },
    )
}
