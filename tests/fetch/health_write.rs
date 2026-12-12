use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use conveyor::app::{HealthAsked, HealthKey};
use conveyor::model::health::Period;
use conveyor::sources::health_cache::HealthCache;
use conveyor::worker::{Pacing, Writing, read_health, reread_health, write_health};
use serde_json::{Value, json};

use crate::health_fake::{NOW, Searches, at, page};
use crate::health_months::{events_page, month, read};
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
    let asked = HealthAsked::default();

    read_and_write(&gh, last_year(), &pacing(&latest, &asked, &cache));

    assert!(dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn stepping_away_and_back_while_the_months_are_written_still_writes_them() {
    let (dir, cache) = cache();
    let latest = Arc::new(Mutex::new(Some(last_year())));
    let asked = Arc::new(HealthAsked::default());
    let moved = Arc::clone(&latest);
    let stepped = Arc::clone(&asked);
    let gh = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            let week = health_key(Period::Week, at(NOW));
            *moved.lock().unwrap() = Some(week.clone());
            stepped.add(&week);
            *moved.lock().unwrap() = Some(last_year());
        }
        Ok(events_page(&[]))
    });

    read_and_write(&gh, last_year(), &pacing(&latest, &asked, &cache));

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
    let asked = HealthAsked::default();

    read_and_write(&gh, last_year(), &pacing(&latest, &asked, &cache));

    assert!(!dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn a_new_request_for_the_period_while_its_months_are_written_writes_none() {
    let (dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let asked = Arc::new(HealthAsked::default());
    let again = Arc::clone(&asked);
    let gh = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            again.add(&last_year());
        }
        Ok(events_page(&[]))
    });

    read_and_write(&gh, last_year(), &pacing(&latest, &asked, &cache));

    assert!(!dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn a_re_read_asked_while_the_months_are_written_reads_the_whole_period() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let asked = Arc::new(HealthAsked::default());
    let again = Arc::clone(&asked);
    let first = Searches::new(move |q, _| {
        if q.contains(MOVED) {
            again.add(&last_year());
        }
        Ok(events_page(&[]))
    });
    read_and_write(&first, last_year(), &pacing(&latest, &asked, &cache));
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
    let asked = HealthAsked::default();

    read_and_write(&gh, last_year(), &pacing(&latest, &asked, &cache));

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
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_5),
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
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_5),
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
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_5),
    );

    let december = cache
        .load("acme/webapp", month("2026-12-10T00:00:00Z"))
        .unwrap();
    assert_eq!(december[0].events.len(), 4);
}

#[test]
fn a_month_whose_kick_was_followed_by_a_commit_is_written() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| {
        Ok(open_pull(&[
            queued("2026-12-31T09:00:00Z"),
            kicked("2026-12-31T10:00:00Z"),
            committed("2026-12-31T11:00:00Z"),
        ]))
    });
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_5),
    );

    assert!(
        cache
            .load("acme/webapp", month("2026-12-10T00:00:00Z"))
            .is_some()
    );
}

#[test]
fn a_month_whose_open_add_was_followed_only_by_a_commit_is_left_to_a_later_reading() {
    let (_dir, cache) = cache();
    let latest = Mutex::new(Some(last_year()));
    let gh = Searches::new(|_, _| {
        Ok(open_pull(&[
            queued("2026-12-31T09:00:00Z"),
            committed("2026-12-31T09:30:00Z"),
        ]))
    });
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_5),
    );

    assert_eq!(
        cache.load("acme/webapp", month("2026-12-10T00:00:00Z")),
        None
    );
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
    let asked = HealthAsked::default();

    read_and_write(
        &gh,
        last_year(),
        &pacing_at(&latest, &asked, &cache, &jan_8),
    );

    assert!(
        cache
            .load("acme/webapp", month("2026-12-10T00:00:00Z"))
            .is_some()
    );
}

#[test]
fn a_period_starting_inside_a_month_that_ended_less_than_a_week_ago_is_searched_from_its_start() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|_, _| Ok(open_pull(&[queued("2027-11-30T23:00:00Z")])));

    read(
        &gh,
        Some(&cache),
        "2027-11-30T22:00:00Z",
        None,
        "2027-12-03T00:00:00Z",
    )
    .unwrap();

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2027-11-30T22:00:00+00:00"
    );
}

#[test]
fn a_period_starting_inside_a_month_that_ended_a_week_ago_reads_and_writes_it_whole() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|_, _| Ok(open_pull(&[queued("2027-11-30T23:00:00Z")])));

    read(
        &gh,
        Some(&cache),
        "2027-11-30T22:00:00Z",
        None,
        "2027-12-09T00:00:00Z",
    )
    .unwrap();

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2027-11-01T00:00:00+00:00"
    );
    assert!(
        cache
            .load("acme/webapp", month("2027-11-15T00:00:00Z"))
            .is_some()
    );
}

#[test]
fn a_period_starting_inside_an_ended_month_a_cache_cannot_hold_is_searched_from_its_start() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let cache = HealthCache::new(blocked);
    let gh = Searches::new(|_, _| Ok(events_page(&[])));

    read(
        &gh,
        Some(&cache),
        "2027-11-30T22:00:00Z",
        None,
        "2027-12-20T00:00:00Z",
    )
    .unwrap();

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2027-11-30T22:00:00+00:00"
    );
}

#[test]
fn a_reading_a_cache_cannot_hold_sends_no_catch_up_search() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let cache = HealthCache::new(blocked);
    let gh = Searches::new(|_, _| Ok(events_page(&[])));

    read(
        &gh,
        Some(&cache),
        "2027-01-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap();

    assert_eq!(gh.queries().len(), 1);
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

fn no_write(_: Writing) {}

fn read_and_write(gh: &Searches, key: HealthKey, pacing: &Pacing) {
    let writings = Mutex::new(Vec::new());
    let write = |writing| writings.lock().unwrap().push(writing);
    read_health(
        gh,
        key,
        0,
        &Pacing {
            write: &write,
            ..*pacing
        },
        &|_| {},
    );
    for writing in writings.into_inner().unwrap() {
        write_health(gh, writing, pacing);
    }
}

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
    asked: &'a HealthAsked,
    cache: &'a HealthCache,
) -> Pacing<'a> {
    Pacing {
        latest,
        rate_limit: Box::leak(Box::default()),
        now: &now,
        wait: &no_wait,
        cache: Some(cache),
        asked,
        write: &no_write,
    }
}

fn pacing_at<'a>(
    latest: &'a Mutex<Option<HealthKey>>,
    asked: &'a HealthAsked,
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

fn committed(at: &str) -> Value {
    json!({"__typename": "PullRequestCommit", "commit": {"committedDate": at}})
}

fn open_pull(items: &[Value]) -> Value {
    json!({"data": {"search": {"issueCount": 1,
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{"number": 7, "url": "https://github.com/acme/webapp/pull/7",
            "baseRefName": "main", "state": "OPEN",
            "timelineItems": {"nodes": items}}]}}})
}
