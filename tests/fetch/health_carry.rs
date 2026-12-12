use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use conveyor::sources::failure::{Failure, FailureKind};

use crate::health_fake::{
    HOLD, Kept, NETWORK_DOWN, NOW, RATE_LIMITED, Searches, at, eight_windows, fetch_after,
    fetch_kept, midnight, page, total, until_set, waiting,
};

#[test]
fn a_reading_with_no_limit_kept_sends_four_calls_at_once() {
    let kept = Kept::new();
    let first = Searches::new(once_limited());
    fetch_after(&first, &kept, &|| true);
    kept.pass(Duration::from_secs(3600));
    let gh = eight_windows(|_| None).holding_until(5, HOLD);

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 8);
    assert_eq!(gh.peak(), 4);
    assert!(fetched.waits.is_empty());
}

#[test]
fn a_reading_started_during_a_limit_waits_out_what_is_left_before_its_first_call() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.pass(Duration::from_secs(20));
    let gh = eight_windows(|_| None);

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 8);
    assert_eq!(total(&fetched.waits), Duration::from_secs(39));
    assert_eq!(fetched.progress[0], waiting(0, 1));
}

#[test]
fn a_limit_after_an_earlier_one_ran_out_waits_the_next_step() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.pass(Duration::from_secs(300));
    let gh = Searches::new(once_limited());

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(120));
}

#[test]
fn a_call_that_succeeds_resets_the_step_for_the_next_reading() {
    let kept = Kept::new();
    let first = Searches::new(once_limited());
    fetch_after(&first, &kept, &|| true);
    kept.pass(Duration::from_secs(60));
    let gh = Searches::new(once_limited());

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
}

#[test]
fn a_reading_dropped_mid_wait_leaves_the_rest_of_the_wait_to_the_next() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(gh.queries().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(59));
}

#[test]
fn a_reading_that_gives_up_keeps_the_limit_for_the_next() {
    let kept = Kept::new();
    let first = Searches::new(|_, _| Err(limited()));
    let failed = fetch_after(&first, &kept, &|| true);
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(failed.result.unwrap_err().kind(), FailureKind::RateLimited);
    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(300));
}

#[test]
fn a_reading_whose_first_page_answers_after_the_kept_wait_goes_back_to_four_calls() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.pass(Duration::from_millis(58_990));
    let gh = eight_windows(|_| None).holding_until(5, HOLD);

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 8);
    assert_eq!(gh.peak(), 4);
    assert_eq!(total(&fetched.waits), Duration::from_millis(10));
}

#[test]
fn a_first_page_lost_to_the_network_after_the_kept_wait_still_goes_back_to_four_calls() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    let gh = eight_windows(|call| (call == 1).then(|| Failure::said_by_gh(NETWORK_DOWN.into())))
        .holding_until(5, HOLD);

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 8);
    assert_eq!(gh.peak(), 4);
}

#[test]
fn a_clock_set_back_cannot_stretch_the_kept_wait() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.rewind(Duration::from_secs(3600));
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
}

#[test]
fn a_page_that_answers_after_a_wait_clears_the_kept_limit_set_by_a_clock_set_back() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.rewind(Duration::from_secs(3600));
    let first = Searches::new(|_, _| Ok(page(1, None, &[1])));
    fetch_after(&first, &kept, &|| true);
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert!(fetched.waits.is_empty());
}

#[test]
fn a_page_answering_after_its_wait_keeps_a_newer_limit_met_meanwhile() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    let met = AtomicBool::new(false);
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    fetch_kept(
        &gh,
        &kept,
        midnight(),
        None,
        &|| true,
        &|_| {
            if kept.now() >= at(NOW + 60) && !met.swap(true, Ordering::SeqCst) {
                dropped_when_limited(&kept);
            }
        },
        &|_| {},
    );
    let next = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&next, &kept, &|| true);

    assert_eq!(total(&fetched.waits), Duration::from_secs(119));
}

#[test]
fn a_limit_that_ended_longer_ago_than_the_largest_wait_starts_the_next_at_one_minute() {
    let kept = Kept::new();
    let first = Searches::new(|_, _| Err(limited()));
    fetch_after(&first, &kept, &|| true);
    kept.pass(Duration::from_secs(3600));
    let gh = Searches::new(once_limited());

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(60));
}

#[test]
fn a_reading_skipped_during_a_limit_reports_nothing() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));

    let fetched = fetch_after(&gh, &kept, &|| false);

    assert_eq!(fetched.result, Ok(None));
    assert!(fetched.progress.is_empty());
    assert!(gh.queries().is_empty());
}

#[test]
fn pages_in_flight_when_the_limit_hit_keep_the_step() {
    let kept = Kept::new();
    let limit_seen = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&limit_seen);
    let calls = AtomicUsize::new(0);
    let first = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(page(1500, None, &[])),
        1 => Err(limited()),
        call => {
            until_set(&seen);
            Ok(page(1, None, &[u64::try_from(call).unwrap()]))
        }
    })
    .holding_until(2, HOLD);
    let answered = AtomicBool::new(false);
    let fetched = fetch_kept(
        &first,
        &kept,
        midnight(),
        None,
        &|| !answered.load(Ordering::SeqCst),
        &|_| {},
        &|step| {
            limit_seen.store(step.waiting, Ordering::SeqCst);
            if step.done == 2 {
                answered.store(true, Ordering::SeqCst);
            }
        },
    );
    kept.pass(Duration::from_secs(300));
    let gh = Searches::new(once_limited());

    let next = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result, Ok(None));
    assert_eq!(next.result.unwrap().unwrap().len(), 1);
    assert_eq!(total(&next.waits), Duration::from_secs(120));
}

fn limited() -> Failure {
    Failure::said_by_gh(RATE_LIMITED.into())
}

fn once_limited() -> impl Fn(&str, Option<&str>) -> Result<serde_json::Value, Failure> {
    let calls = AtomicUsize::new(0);
    move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(limited()),
        _ => Ok(page(1, None, &[1])),
    }
}

fn dropped_when_limited(kept: &Kept) {
    let gh = Searches::new(|_, _| Err(limited()));
    let waited = AtomicBool::new(false);
    let fetched = fetch_kept(
        &gh,
        kept,
        midnight(),
        None,
        &|| !waited.load(Ordering::SeqCst),
        &|_| waited.store(true, Ordering::SeqCst),
        &|_| {},
    );
    assert_eq!(fetched.result, Ok(None));
}
