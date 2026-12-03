use std::fs;
use std::sync::Mutex;
use std::time::SystemTime;

use conveyor::model::health::{EventKind, Pull};
use conveyor::model::prs::parse_timestamp;
use conveyor::sources::failure::Failure;
use conveyor::sources::health::{Pace, Search};
use conveyor::sources::health_cache::{HealthCache, Month, read_cached};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::health_fake::Searches;
use crate::support::health_event;

#[test]
fn a_period_takes_its_ended_months_from_disk_and_asks_github_only_for_the_rest() {
    let (dir, cache) = cache();
    cache.store(
        "acme/webapp",
        month("2027-01-10T00:00:00Z"),
        &[pull(7, &[(EventKind::Kicked, "2027-01-10T00:00:00Z")])],
    );
    cache.store(
        "acme/webapp",
        month("2027-02-10T00:00:00Z"),
        &[pull(9, &[(EventKind::Queued, "2027-02-10T00:00:00Z")])],
    );
    let gh = answering(&[(7, &[("MergedEvent", "2027-03-05T00:00:00Z")])]);

    let pulls = read(
        &gh,
        Some(&cache),
        "2027-01-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap()
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-03-01T00:00:00+00:00"
    );
    assert_eq!(pulls.len(), 2);
    assert_eq!(pulls[0].number, 7);
    assert_eq!(pulls[0].url, "https://github.com/acme/webapp/pull/7");
    assert_eq!(
        pulls[0].events[0],
        health_event(time("2027-01-10T00:00:00Z"), EventKind::Kicked)
    );
    assert_eq!(
        pulls[0].events[1],
        health_event(time("2027-03-05T00:00:00Z"), EventKind::Merged)
    );
    assert_eq!(pulls[0].events.len(), 2);
    assert_eq!(pulls[1].number, 9);
    drop(dir);
}

#[test]
fn an_event_both_on_disk_and_from_github_counts_once() {
    let (_dir, cache) = cache();
    cache.store(
        "acme/webapp",
        month("2027-02-10T00:00:00Z"),
        &[pull(7, &[(EventKind::Queued, "2027-02-27T00:00:00Z")])],
    );
    let gh = answering(&[(
        7,
        &[
            ("AddedToMergeQueueEvent", "2027-02-27T00:00:00Z"),
            ("MergedEvent", "2027-03-02T00:00:00Z"),
        ],
    )]);

    let pulls = read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap()
    .unwrap();

    assert_eq!(pulls[0].events.len(), 2);
}

#[test]
fn a_month_is_written_once_it_ended_a_full_day_ago() {
    let (_dir, cache) = cache();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")])]);

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-02T00:00:00Z",
    )
    .unwrap();

    assert!(
        cache
            .load("acme/webapp", month("2027-02-10T00:00:00Z"))
            .is_some()
    );
}

#[test]
fn a_month_that_ended_less_than_a_day_ago_is_not_written() {
    let (_dir, cache) = cache();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")])]);

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-01T23:59:59Z",
    )
    .unwrap();

    assert_eq!(
        cache.load("acme/webapp", month("2027-02-10T00:00:00Z")),
        None
    );
}

#[test]
fn a_month_that_ended_less_than_a_day_ago_is_asked_of_github_even_when_on_disk() {
    let (_dir, cache) = cache();
    cache.store(
        "acme/webapp",
        month("2027-02-10T00:00:00Z"),
        &[pull(9, &[(EventKind::Queued, "2027-02-10T00:00:00Z")])],
    );
    let gh = answering(&[]);

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-01T23:59:59Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-02-01T00:00:00+00:00"
    );
}

#[test]
fn a_month_that_ended_a_full_day_ago_is_read_from_disk() {
    let (_dir, cache) = cache();
    cache.store(
        "acme/webapp",
        month("2027-02-10T00:00:00Z"),
        &[pull(9, &[(EventKind::Queued, "2027-02-10T00:00:00Z")])],
    );
    let gh = answering(&[]);

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-02T00:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-03-01T00:00:00+00:00"
    );
}

#[test]
fn a_period_starting_inside_an_ended_utc_month_reads_that_month_whole() {
    let (_dir, cache) = cache();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-03-15T00:00:00Z")])]);

    read(
        &gh,
        Some(&cache),
        "2027-03-31T22:00:00Z",
        None,
        "2027-05-10T00:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-03-01T00:00:00+00:00"
    );
    assert_eq!(
        queries[1],
        "repo:acme/webapp is:pr updated:>=2027-05-10T00:00:00+00:00"
    );
    assert_eq!(
        cache
            .load("acme/webapp", month("2027-03-15T00:00:00Z"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cache.load("acme/webapp", month("2027-04-15T00:00:00Z")),
        Some(Vec::new())
    );
    assert_eq!(
        cache.load("acme/webapp", month("2027-05-01T00:00:00Z")),
        None
    );
}

#[test]
fn a_period_starting_inside_an_ended_utc_month_reuses_it_next_time() {
    let (_dir, cache) = cache();
    let first = answering(&[]);
    read(
        &first,
        Some(&cache),
        "2027-03-31T22:00:00Z",
        None,
        "2027-05-10T00:00:00Z",
    )
    .unwrap();
    let gh = answering(&[]);

    read(
        &gh,
        Some(&cache),
        "2027-03-31T22:00:00Z",
        None,
        "2027-05-10T00:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-05-01T00:00:00+00:00"
    );
}

#[test]
fn a_period_starting_inside_a_month_still_running_is_searched_from_its_start() {
    let (_dir, cache) = cache();
    let gh = answering(&[]);

    read(
        &gh,
        Some(&cache),
        "2027-05-09T22:00:00Z",
        None,
        "2027-05-10T08:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-05-09T22:00:00+00:00"
    );
}

#[test]
fn a_closed_period_ending_inside_a_utc_month_reads_that_month_whole() {
    let (_dir, cache) = cache();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2026-12-31T23:00:00Z")])]);

    read(
        &gh,
        Some(&cache),
        "2025-12-31T22:00:00Z",
        Some("2026-12-31T22:00:00Z"),
        "2027-01-15T08:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2025-12-01T00:00:00+00:00 created:<=2027-01-01T00:00:00+00:00"
    );
    assert_eq!(
        queries[1],
        "repo:acme/webapp is:pr updated:>=2027-01-15T08:00:00+00:00 created:<=2027-01-01T00:00:00+00:00"
    );
    assert_eq!(
        cache
            .load("acme/webapp", month("2026-12-15T00:00:00Z"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cache.load("acme/webapp", month("2025-12-15T00:00:00Z")),
        Some(Vec::new())
    );
}

#[test]
fn a_closed_period_read_once_costs_no_call() {
    let (_dir, cache) = cache();
    let first = answering(&[(7, &[("AddedToMergeQueueEvent", "2026-06-01T00:00:00Z")])]);
    read(
        &first,
        Some(&cache),
        "2025-12-31T22:00:00Z",
        Some("2026-12-31T22:00:00Z"),
        "2027-01-15T08:00:00Z",
    )
    .unwrap();
    let gh = answering(&[]);

    let pulls = read(
        &gh,
        Some(&cache),
        "2025-12-31T22:00:00Z",
        Some("2026-12-31T22:00:00Z"),
        "2027-01-15T08:00:00Z",
    )
    .unwrap()
    .unwrap();

    assert!(gh.queries().is_empty());
    assert_eq!(pulls.len(), 1);
}

#[test]
fn a_pull_request_updated_while_the_reading_runs_still_lands_in_its_month() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|q, _| {
        if q.contains("updated:>=2027-03-10T00:00:00+00:00") {
            Ok(events_page(&[(
                7,
                &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")],
            )]))
        } else {
            Ok(events_page(&[]))
        }
    });

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap();

    let february = cache
        .load("acme/webapp", month("2027-02-10T00:00:00Z"))
        .unwrap();
    assert_eq!(february.len(), 1);
    assert_eq!(february[0].number, 7);
}

#[test]
fn a_failed_look_for_pull_requests_updated_meanwhile_writes_nothing() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|q, _| {
        if q.contains("updated:>=2027-03-10T00:00:00+00:00") {
            Err("HTTP 404".to_string().into())
        } else {
            Ok(events_page(&[(
                7,
                &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")],
            )]))
        }
    });

    let pulls = read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap()
    .unwrap();

    assert_eq!(pulls.len(), 1);
    assert_eq!(
        cache.load("acme/webapp", month("2027-02-10T00:00:00Z")),
        None
    );
}

#[test]
fn last_year_at_a_negative_offset_keeps_its_bound_while_january_runs() {
    let (_dir, cache) = cache();
    let gh = answering(&[]);

    read(
        &gh,
        Some(&cache),
        "2026-01-01T05:00:00Z",
        Some("2027-01-01T05:00:00Z"),
        "2027-01-20T12:00:00Z",
    )
    .unwrap();

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2026-01-01T00:00:00+00:00 created:<=2027-01-01T05:00:00+00:00"
    );
}

#[test]
fn a_failed_reading_writes_nothing() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|_, _| Err("HTTP 404".to_string().into()));

    let result = read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    );

    assert!(result.is_err());
    assert_eq!(
        cache.load("acme/webapp", month("2027-02-10T00:00:00Z")),
        None
    );
}

#[test]
fn an_abandoned_reading_writes_nothing() {
    let (_dir, cache) = cache();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")])]);

    let result = read_pacing(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
        &|| false,
    );

    assert_eq!(result.unwrap(), None);
    assert_eq!(
        cache.load("acme/webapp", month("2027-02-10T00:00:00Z")),
        None
    );
}

#[test]
fn a_reading_with_a_minute_over_the_search_cap_writes_nothing() {
    let (_dir, cache) = cache();
    let gh = Searches::new(|q, after| {
        if q.contains("updated:>=") {
            Ok(search(5000, after.is_none().then_some("more"), &[]))
        } else {
            Ok(search(1, None, &[]))
        }
    });

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap();

    assert_eq!(
        cache.load("acme/webapp", month("2027-02-10T00:00:00Z")),
        None
    );
}

#[test]
fn a_file_of_another_version_is_read_again_and_rewritten() {
    let (dir, cache) = cache();
    cache.store(
        "acme/webapp",
        month("2027-02-10T00:00:00Z"),
        &[pull(9, &[(EventKind::Queued, "2027-02-10T00:00:00Z")])],
    );
    let file = dir.path().join("acme/webapp/2027-02.json");
    let older = fs::read_to_string(&file)
        .unwrap()
        .replace("\"version\":2", "\"version\":1");
    fs::write(&file, older).unwrap();
    let gh = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")])]);

    read(
        &gh,
        Some(&cache),
        "2027-02-01T00:00:00Z",
        None,
        "2027-03-10T00:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-02-01T00:00:00+00:00"
    );
    assert_eq!(
        queries[1],
        "repo:acme/webapp is:pr updated:>=2027-03-10T00:00:00+00:00"
    );
    assert_eq!(
        cache
            .load("acme/webapp", month("2027-02-10T00:00:00Z"))
            .unwrap()[0]
            .number,
        7
    );
}

#[test]
fn without_a_cache_a_period_is_searched_from_its_own_start() {
    let gh = answering(&[]);

    read(
        &gh,
        None,
        "2027-03-31T22:00:00Z",
        None,
        "2027-05-10T00:00:00Z",
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-03-31T22:00:00+00:00"
    );
}

pub fn cache() -> (TempDir, HealthCache) {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    (dir, cache)
}

pub fn read(
    gh: &Searches,
    cache: Option<&HealthCache>,
    since: &str,
    until: Option<&str>,
    now: &str,
) -> Result<Option<Vec<Pull>>, Failure> {
    read_pacing(gh, cache, since, until, now, &|| true)
}

fn read_pacing(
    gh: &Searches,
    cache: Option<&HealthCache>,
    since: &str,
    until: Option<&str>,
    now: &str,
    still_latest: &(dyn Fn() -> bool + Sync),
) -> Result<Option<Vec<Pull>>, Failure> {
    let now = time(now);
    let pace = Pace {
        still_latest,
        wait: &|_| {},
        now: &|| now,
        rate_limit: &Mutex::default(),
    };
    let cached = read_cached(
        gh,
        cache,
        &Search {
            repo: "acme/webapp",
            since: time(since),
            until: until.map(time),
            now,
        },
        &pace,
        &mut |_| {},
    )?;
    Ok(cached.map(|cached| {
        if let Some(keep) = cached.keep {
            keep.write(gh, &pace);
        }
        cached.pulls
    }))
}

pub fn answering(pulls: &'static [(u64, &'static [(&'static str, &'static str)])]) -> Searches {
    Searches::new(move |_, _| Ok(events_page(pulls)))
}

pub fn events_page(pulls: &[(u64, &[(&str, &str)])]) -> Value {
    let nodes: Vec<Value> = pulls
        .iter()
        .map(|(number, events)| {
            let items: Vec<Value> = events
                .iter()
                .map(|(kind, at)| json!({"__typename": kind, "createdAt": at}))
                .collect();
            json!({"number": number, "url": format!("https://github.com/acme/webapp/pull/{number}"),
                    "timelineItems": {"nodes": items}})
        })
        .collect();
    json!({"data": {"search": {"issueCount": nodes.len(),
            "pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": nodes}}})
}

fn search(count: u64, after: Option<&str>, numbers: &[u64]) -> Value {
    crate::health_fake::page(count, after, numbers)
}

pub fn time(at: &str) -> SystemTime {
    parse_timestamp(at).unwrap()
}

pub fn month(at: &str) -> Month {
    Month::of(time(at))
}

fn pull(number: u64, events: &[(EventKind, &str)]) -> Pull {
    let mut pull = Pull {
        number,
        events: events
            .iter()
            .map(|(kind, at)| health_event(time(at), *kind))
            .collect(),
        ..Default::default()
    };
    pull.url = format!("https://github.com/acme/webapp/pull/{number}");
    pull
}
