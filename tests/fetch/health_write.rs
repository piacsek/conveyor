use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use conveyor::app::HealthKey;
use conveyor::model::health::Period;
use conveyor::sources::health_cache::HealthCache;
use conveyor::worker::{Pacing, read_health, reread_health};
use serde_json::{Value, json};

use crate::health_fake::{NOW, Searches, at, page};
use crate::health_months::{events_page, month};
use crate::support::health_key;

const MOVED: &str = "updated:>=2027-01-15T";

#[test]
fn stepping_to_another_period_while_the_months_are_written_still_writes_them() {
    let (dir, cache) = cache();
    let latest = Arc::new(Mutex::new(Some(last_year())));
    let moved = Arc::clone(&latest);
    let gh = Searches::new(move |q, after| {
        if !q.contains(MOVED) {
            return Ok(events_page(&[]));
        }
        *moved.lock().unwrap() = Some(health_key(Period::Week, at(NOW)));
        Ok(page(150, after.is_none().then_some("c1"), &[]))
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );

    assert!(dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn quitting_while_the_months_are_written_writes_none() {
    let (dir, cache) = cache();
    let latest = Arc::new(Mutex::new(Some(last_year())));
    let quit = Arc::clone(&latest);
    let gh = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            *quit.lock().unwrap() = None;
        }
        Ok(events_page(&[]))
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );

    assert!(!dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn a_new_request_for_the_period_while_its_months_are_written_writes_none() {
    let (dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let asked = Arc::new(AtomicU64::new(0));
    let again = Arc::clone(&asked);
    let gh = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            again.fetch_add(1, Ordering::SeqCst);
        }
        Ok(events_page(&[]))
    });

    read_health(
        &gh,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );

    assert!(!dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn a_re_read_asked_while_the_months_are_written_reads_the_whole_period() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let asked = Arc::new(AtomicU64::new(0));
    let again = Arc::clone(&asked);
    let first = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            again.fetch_add(1, Ordering::SeqCst);
        }
        Ok(events_page(&[]))
    });
    read_health(
        &first,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );
    let gh = Searches::new(|_, _| Ok(events_page(&[])));

    reread_health(
        &gh,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2026-01-01T00:00:00+00:00 created:<=2027-01-01T00:00:00+00:00"
    );
}

#[test]
fn a_pull_request_updated_just_before_the_reading_started_lands_in_its_month() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|q, _| {
        if q.contains("updated:>=2027-01-15T07:55:00+00:00") {
            Ok(events_page(&[(
                7,
                &[("AddedToMergeQueueEvent", "2026-12-10T00:00:00Z")],
            )]))
        } else {
            Ok(events_page(&[]))
        }
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing(&latest, &asked, &cache),
        &|_| {},
    );

    let december = cache
        .load("acme/webapp", month("2026-12-10T00:00:00Z"))
        .unwrap();
    assert_eq!(december.len(), 1);
    assert_eq!(december[0].number, 7);
}

#[test]
fn a_month_with_an_open_kick_not_followed_yet_is_left_to_a_later_reading() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| {
        Ok(open_pull(&[
            queued("2026-12-31T09:00:00Z"),
            kicked("2026-12-31T10:00:00Z"),
        ]))
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing_at(&latest, &asked, &cache, &jan_5),
        &|_| {},
    );

    assert_eq!(
        cache.load("acme/webapp", month("2026-12-10T00:00:00Z")),
        None
    );
}

#[test]
fn a_month_with_an_open_pull_request_still_in_the_queue_is_left_to_a_later_reading() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| Ok(open_pull(&[queued("2026-12-31T09:00:00Z")])));
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing_at(&latest, &asked, &cache, &jan_5),
        &|_| {},
    );

    assert_eq!(
        cache.load("acme/webapp", month("2026-12-10T00:00:00Z")),
        None
    );
}

#[test]
fn a_month_whose_kick_was_followed_is_written_with_what_followed() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| {
        Ok(open_pull(&[
            queued("2026-12-31T09:00:00Z"),
            kicked("2026-12-31T10:00:00Z"),
            queued("2027-01-03T09:00:00Z"),
            json!({"__typename": "MergedEvent", "createdAt": "2027-01-03T10:00:00Z"}),
        ]))
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing_at(&latest, &asked, &cache, &jan_5),
        &|_| {},
    );

    let december = cache
        .load("acme/webapp", month("2026-12-10T00:00:00Z"))
        .unwrap();
    assert_eq!(december[0].events.len(), 4);
}

#[test]
fn a_month_with_an_open_kick_not_followed_for_a_week_is_written() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| {
        Ok(open_pull(&[
            queued("2026-12-31T09:00:00Z"),
            kicked("2026-12-31T10:00:00Z"),
        ]))
    });
    let asked = AtomicU64::new(0);

    read_health(
        &gh,
        last_year(),
        0,
        &pacing_at(&latest, &asked, &cache, &jan_8),
        &|_| {},
    );

    assert!(
        cache
            .load("acme/webapp", month("2026-12-10T00:00:00Z"))
            .is_some()
    );
}

const JAN_5: u64 = 1_798_761_600 + 4 * 86_400;
const JAN_8: u64 = 1_798_761_600 + 7 * 86_400;

fn last_year() -> HealthKey {
    health_key(Period::LastYear, at(1_767_225_600))
}

fn cache() -> (tempfile::TempDir, HealthCache) {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    (dir, cache)
}

fn no_wait(_: Duration) {}

fn now() -> SystemTime {
    at(NOW)
}

fn jan_5() -> SystemTime {
    at(JAN_5)
}

fn jan_8() -> SystemTime {
    at(JAN_8)
}

fn pacing<'a>(
    latest: &'a Mutex<Option<HealthKey>>,
    asked: &'a AtomicU64,
    cache: &'a HealthCache,
) -> Pacing<'a> {
    Pacing {
        latest,
        rate_limit: Box::leak(Box::default()),
        now: &now,
        wait: &no_wait,
        cache: Some(cache),
        asked,
    }
}

fn pacing_at<'a>(
    latest: &'a Mutex<Option<HealthKey>>,
    asked: &'a AtomicU64,
    cache: &'a HealthCache,
    now: &'a (dyn Fn() -> SystemTime + Sync),
) -> Pacing<'a> {
    Pacing {
        now,
        ..pacing(latest, asked, cache)
    }
}

fn queued(at: &str) -> Value {
    json!({"__typename": "AddedToMergeQueueEvent", "createdAt": at})
}

fn kicked(at: &str) -> Value {
    json!({"__typename": "RemovedFromMergeQueueEvent", "createdAt": at, "reason": "FAILED_CHECKS"})
}

fn open_pull(items: &[Value]) -> Value {
    json!({"data": {"search": {"issueCount": 1,
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{"number": 7, "url": "https://github.com/acme/webapp/pull/7",
            "baseRefName": "main", "state": "OPEN",
            "timelineItems": {"nodes": items}}]}}})
}
