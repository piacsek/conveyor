use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use serde_json::{Value, json};

const HOURS: u64 = 2 * 366 * 24;
const PAGE: usize = 100;
const MAX_SLOTS: u64 = 3;

struct Search {
    from: SystemTime,
    to: Option<SystemTime>,
    until: Option<SystemTime>,
}

impl Search {
    fn parse(query: &str) -> Search {
        let mut search = Search {
            from: UNIX_EPOCH,
            to: None,
            until: None,
        };
        for term in query.split_whitespace() {
            if let Some(updated) = term.strip_prefix("updated:") {
                match updated.strip_prefix(">=") {
                    Some(from) => search.from = time(from).unwrap_or(UNIX_EPOCH),
                    None => {
                        let (from, to) = updated.split_once("..").unwrap_or((updated, ""));
                        search.from = time(from).unwrap_or(UNIX_EPOCH);
                        search.to = time(to);
                    }
                }
            } else if let Some(until) = term.strip_prefix("created:<=") {
                search.until = time(until);
            }
        }
        search
    }

    fn finds(&self, pull: &Pull) -> bool {
        pull.updated >= self.from
            && self.to.is_none_or(|to| pull.updated <= to)
            && self.until.is_none_or(|until| pull.created <= until)
    }
}

fn time(text: &str) -> Option<SystemTime> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(SystemTime::from)
}

struct Pull {
    number: u64,
    created: SystemTime,
    updated: SystemTime,
    items: Vec<(Value, SystemTime)>,
}

pub fn search(now: SystemTime, query: &str, after: Option<&str>) -> Value {
    let search = Search::parse(query);
    let now_hour = hour_of(now);
    let first = now_hour
        .saturating_sub(HOURS)
        .max(hour_of(search.from).saturating_sub(3));
    let last = search.to.map_or(now_hour, |to| hour_of(to).min(now_hour));
    let found: Vec<Pull> = (first..=last)
        .flat_map(|hour| (0..queued_in(hour)).map(move |slot| (hour, slot)))
        .filter_map(|(hour, slot)| pull(hour, slot, now))
        .filter(|pull| search.finds(pull))
        .collect();
    let skip = after.and_then(|after| after.parse().ok()).unwrap_or(0);
    let more = found.len() > skip + PAGE;
    let nodes: Vec<Value> = found.iter().skip(skip).take(PAGE).map(node).collect();
    json!({"data": {"search": {
        "issueCount": found.len(),
        "pageInfo": {"hasNextPage": more, "endCursor": more.then(|| (skip + PAGE).to_string())},
        "nodes": nodes,
    }}})
}

fn hour_of(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() / 3600
}

fn queued_in(hour: u64) -> u64 {
    [0, 1, 1, 2, 1, 0, 1, 1][usize::try_from((hour * 5 + 3) % 8).unwrap_or_default()]
}

fn flaky(hour: u64) -> bool {
    let day = hour / 24;
    day % 41 < 2 || (day % 9 == 4 && hour % 24 < 16)
}

fn pull(hour: u64, slot: u64, now: SystemTime) -> Option<Pull> {
    let queued = UNIX_EPOCH + Duration::from_secs(hour * 3600 + slot * 17 * 60);
    if queued > now {
        return None;
    }
    let seed = (hour * 2_654_435_761 + slot * 40_503) >> 7;
    let minutes = |m: u64| queued + Duration::from_secs(m * 60);
    let created = queued - Duration::from_secs(2 * 3600);
    let mut items = vec![commit(created)];
    if (seed / 100) % 37 == 5 {
        items.push(event("MergedEvent", queued, None));
    } else {
        items.push(event("AddedToMergeQueueEvent", queued, None));
        queue(&mut items, seed, hour, minutes);
    }
    items.retain(|item| item.1 <= now);
    Some(Pull {
        number: hour * MAX_SLOTS + slot,
        created,
        updated: items.iter().map(|item| item.1).max().unwrap_or(created),
        items,
    })
}

fn queue(
    items: &mut Vec<(Value, SystemTime)>,
    seed: u64,
    hour: u64,
    minutes: impl Fn(u64) -> SystemTime,
) {
    let kicked = seed % 100 < if flaky(hour) { 40 } else { 12 };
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
}

fn node(pull: &Pull) -> Value {
    let merged = pull
        .items
        .iter()
        .any(|item| item.0["__typename"] == "MergedEvent");
    json!({
        "number": pull.number,
        "url": format!("https://github.com/acme/webapp/pull/{}", pull.number),
        "baseRefName": "main",
        "state": if merged { "MERGED" } else { "OPEN" },
        "timelineItems": {"nodes": pull.items.iter().map(|item| item.0.clone()).collect::<Vec<_>>()},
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
