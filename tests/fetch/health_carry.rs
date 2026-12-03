use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use conveyor::sources::failure::{Failure, FailureKind};

use crate::health_fake::{
    HOLD, Kept, RATE_LIMITED, Searches, eight_windows, fetch_after, fetch_kept, midnight, page,
    total, waiting,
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
    let gh = eight_windows(|_| None).holding_until(2, HOLD);

    let fetched = fetch_after(&gh, &kept, &|| true);

    assert_eq!(fetched.result.unwrap().unwrap().len(), 8);
    assert_eq!(gh.peak(), 1);
    assert_eq!(total(&fetched.waits), Duration::from_secs(39));
    assert_eq!(fetched.progress[0], waiting(0, 1));
}

#[test]
fn a_limit_after_an_earlier_one_ran_out_waits_the_next_step() {
    let kept = Kept::new();
    dropped_when_limited(&kept);
    kept.pass(Duration::from_secs(600));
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
    kept.pass(Duration::from_secs(600));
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
