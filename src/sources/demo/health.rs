use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::{Value, json};

const HOURS: u64 = 35 * 24;
const FIRST_NUMBER: u64 = 3000;

pub(super) fn history(now: SystemTime) -> Value {
    let mut nodes = Vec::new();
    for hours_ago in (1..=HOURS).rev() {
        let hour = now - Duration::from_secs(hours_ago * 3600);
        for slot in 0..queued_in(hours_ago) {
            let seed = (hours_ago * 2_654_435_761 + slot * 40_503) >> 7;
            let queued = hour + Duration::from_secs(slot * 17 * 60);
            let number = FIRST_NUMBER + u64::try_from(nodes.len()).unwrap_or_default();
            nodes.push(pull(number, queued, seed, flaky(hours_ago), now));
        }
    }
    json!({"data": {"search": {
        "issueCount": nodes.len(),
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": nodes,
    }}})
}

fn queued_in(hours_ago: u64) -> u64 {
    [0, 1, 1, 2, 1, 0, 1, 1][usize::try_from((hours_ago * 5 + 3) % 8).unwrap_or_default()]
}

fn flaky(hours_ago: u64) -> bool {
    (60..100).contains(&hours_ago) || (200..215).contains(&hours_ago)
}

fn pull(number: u64, queued: SystemTime, seed: u64, flaky: bool, now: SystemTime) -> Value {
    let minutes = |m: u64| queued + Duration::from_secs(m * 60);
    let mut items = vec![
        commit(queued - Duration::from_secs(2 * 3600)),
        event("AddedToMergeQueueEvent", queued, None),
    ];
    let kicked = seed % 100 < if flaky { 40 } else { 12 };
    if kicked {
        items.push(event(
            "RemovedFromMergeQueueEvent",
            minutes(20),
            Some("failed_checks"),
        ));
        if (seed / 100).is_multiple_of(4) {
            items.push(commit(minutes(30)));
        }
        items.push(event("AddedToMergeQueueEvent", minutes(40), None));
        items.push(event(
            "RemovedFromMergeQueueEvent",
            minutes(70),
            Some("merged"),
        ));
        items.push(event("MergedEvent", minutes(70), None));
    } else if (seed / 100).is_multiple_of(23) {
        items.push(event(
            "RemovedFromMergeQueueEvent",
            minutes(10),
            Some("manual"),
        ));
    } else if (seed / 100).is_multiple_of(29) {
        items.push(event(
            "RemovedFromMergeQueueEvent",
            minutes(15),
            Some("merge_conflict"),
        ));
    } else {
        items.push(event(
            "RemovedFromMergeQueueEvent",
            minutes(30),
            Some("merged"),
        ));
        items.push(event("MergedEvent", minutes(30), None));
    }
    items.retain(|item| item.1 <= now);
    json!({
        "number": number,
        "url": format!("https://github.com/acme/webapp/pull/{number}"),
        "timelineItems": {"nodes": items.into_iter().map(|item| item.0).collect::<Vec<_>>()},
    })
}

fn stamp(at: SystemTime) -> String {
    DateTime::<Utc>::from(at)
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

fn event(kind: &str, at: SystemTime, reason: Option<&str>) -> (Value, SystemTime) {
    (
        json!({"__typename": kind, "createdAt": stamp(at), "reason": reason}),
        at,
    )
}

fn commit(at: SystemTime) -> (Value, SystemTime) {
    (
        json!({"__typename": "PullRequestCommit", "commit": {"committedDate": stamp(at)}}),
        at,
    )
}
