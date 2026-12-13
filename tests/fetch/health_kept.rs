use chrono::{DateTime, SecondsFormat, Utc};
use conveyor::model::health::{EventKind, Period, Pull, totals};
use serde_json::json;

use crate::health_fake::Searches;
use crate::health_months::{answering, cache, month, read, time};
use crate::support::health_event;

#[test]
fn the_last_three_months_keep_the_month_they_start_inside_and_read_only_the_running_one_next() {
    let (_dir, cache) = cache();
    let now = "2027-05-31T10:00:00Z";
    let start = Period::ThreeMonths.start(time(now), 0);
    let since = DateTime::<Utc>::from(start).to_rfc3339_opts(SecondsFormat::Secs, true);
    let first = answering(&[(7, &[("AddedToMergeQueueEvent", "2027-02-10T00:00:00Z")])]);
    read(&first, Some(&cache), &since, None, now).unwrap();
    let gh = answering(&[]);

    let kept = read(&gh, Some(&cache), &since, None, now).unwrap().unwrap();

    let queries = gh.queries();
    assert_eq!(
        first.queries()[0],
        "repo:acme/webapp is:pr updated:>=2027-02-01T00:00:00+00:00"
    );
    assert_eq!(
        cache
            .load("acme/webapp", month("2027-02-28T00:00:00Z"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cache.load("acme/webapp", month("2027-04-30T00:00:00Z")),
        Some(Vec::new())
    );
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0],
        "repo:acme/webapp is:pr updated:>=2027-05-01T00:00:00+00:00"
    );
    assert_eq!(kept.len(), 1);
    assert_eq!(
        totals(&kept, start, Period::ThreeMonths.end(start, 0)).queued,
        0
    );
}

#[test]
fn a_kick_whose_merge_falls_in_the_next_month_counts_the_same_from_disk() {
    let (_dir, cache) = cache();
    let first = kicked_then_merged();
    let live = read(
        &first,
        Some(&cache),
        "2026-01-01T00:00:00Z",
        Some("2027-01-01T00:00:00Z"),
        "2027-01-15T08:00:00Z",
    )
    .unwrap()
    .unwrap();
    let gh = Searches::new(|_, _| Err("HTTP 404".to_string().into()));

    let kept = read(
        &gh,
        Some(&cache),
        "2026-01-01T00:00:00Z",
        Some("2027-01-01T00:00:00Z"),
        "2027-01-15T08:00:00Z",
    )
    .unwrap()
    .unwrap();

    let since = time("2026-01-01T00:00:00Z");
    let until = time("2027-01-01T00:00:00Z");
    assert!(gh.queries().is_empty());
    assert_eq!(totals(&live, since, until).unchanged, 1);
    assert_eq!(totals(&kept, since, until).unchanged, 1);
    assert_eq!(totals(&kept, since, until).kicked, 1);
}

#[test]
fn a_pull_request_read_live_takes_its_state_from_github() {
    let (_dir, cache) = cache();
    let mut queued = Pull {
        number: 7,
        events: vec![health_event(
            time("2027-02-10T00:00:00Z"),
            EventKind::Queued,
        )],
        ..Default::default()
    };
    queued.base = "main".to_string();
    cache.store("acme/webapp", month("2027-02-10T00:00:00Z"), &[queued]);
    let gh = Searches::new(|_, _| {
        Ok(json!({"data": {"search": {"issueCount": 1,
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{"number": 7, "url": "https://github.com/acme/webapp/pull/7",
            "baseRefName": "next", "state": "OPEN",
            "timelineItems": {"nodes": [
                {"__typename": "AddedToMergeQueueEvent", "createdAt": "2027-03-02T09:00:00Z"}
            ]}}]}}}))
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

    assert!(pulls[0].open);
    assert_eq!(pulls[0].base, "next");
}

fn kicked_then_merged() -> Searches {
    Searches::new(|_, _| {
        Ok(json!({"data": {"search": {"issueCount": 1,
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{"number": 7, "url": "https://github.com/acme/webapp/pull/7",
            "timelineItems": {"nodes": [
                {"__typename": "AddedToMergeQueueEvent", "createdAt": "2026-12-30T09:00:00Z"},
                {"__typename": "RemovedFromMergeQueueEvent", "createdAt": "2026-12-30T10:00:00Z",
                    "reason": "FAILED_CHECKS"},
                {"__typename": "AddedToMergeQueueEvent", "createdAt": "2027-01-03T09:00:00Z"},
                {"__typename": "RemovedFromMergeQueueEvent", "createdAt": "2027-01-03T10:00:00Z",
                    "reason": "MERGED"},
                {"__typename": "MergedEvent", "createdAt": "2027-01-03T10:00:01Z"}
            ]}}]}}}))
    })
}
