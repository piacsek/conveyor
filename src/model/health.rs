use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use serde_json::Value;

use crate::model::prs::parse_timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    Today,
    Week,
    Month,
    ThreeMonths,
    Year,
    LastYear,
}

impl Period {
    pub const ALL: [Period; 6] = [
        Period::Today,
        Period::Week,
        Period::Month,
        Period::ThreeMonths,
        Period::Year,
        Period::LastYear,
    ];

    pub fn closed(self) -> bool {
        self == Period::LastYear
    }

    pub fn label(self) -> &'static str {
        match self {
            Period::Today => "today",
            Period::Week => "this week",
            Period::Month => "this month",
            Period::ThreeMonths => "last 3 months",
            Period::Year => "this year",
            Period::LastYear => "last year",
        }
    }

    pub fn start(self, now: SystemTime, offset_secs: i32) -> SystemTime {
        let today = local_date(now, offset_secs);
        let january = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today);
        let first = match self {
            Period::Today => today,
            Period::Week => {
                today - chrono::Days::new(u64::from(today.weekday().num_days_from_monday()))
            }
            Period::Month => today.with_day(1).unwrap_or(today),
            Period::ThreeMonths => today - Months::new(3),
            Period::Year => january,
            Period::LastYear => january - Months::new(12),
        };
        instant(first, offset_secs)
    }

    pub fn end(self, start: SystemTime, offset_secs: i32) -> SystemTime {
        let first = local_date(start, offset_secs);
        let next = match self {
            Period::Today => first + chrono::Days::new(1),
            Period::Week => first + chrono::Days::new(7),
            Period::Month => first + Months::new(1),
            Period::ThreeMonths => latest_day_starting(first) + chrono::Days::new(1),
            Period::Year | Period::LastYear => first + Months::new(12),
        };
        instant(next, offset_secs)
    }
}

fn latest_day_starting(start: NaiveDate) -> NaiveDate {
    let later = start + Months::new(3);
    if (start + chrono::Days::new(1)).day() == 1 {
        (later.with_day(1).unwrap_or(later) + Months::new(1)) - chrono::Days::new(1)
    } else {
        later
    }
}

fn local_date(at: SystemTime, offset_secs: i32) -> NaiveDate {
    let utc = DateTime::<Utc>::from(at);
    (utc + chrono::Duration::seconds(i64::from(offset_secs))).date_naive()
}

fn instant(date: NaiveDate, offset_secs: i32) -> SystemTime {
    let local = date.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc();
    let secs = local.timestamp() - i64::from(offset_secs);
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or_default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Queued,
    Kicked,
    Removed,
    LeftMerged,
    Merged,
    Pushed,
    Committed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub at: SystemTime,
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pull {
    pub number: u64,
    pub url: String,
    pub base: String,
    pub open: bool,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub count: u64,
    pub after: Option<String>,
    pub pulls: Vec<Pull>,
}

pub fn parse_page(value: &Value) -> Result<Page, String> {
    let search = value
        .pointer("/data/search")
        .filter(|search| search.is_object())
        .ok_or_else(|| "GitHub answered no search".to_string())?;
    let page = search.get("pageInfo");
    let after = page
        .filter(|page| page.get("hasNextPage").and_then(Value::as_bool) == Some(true))
        .and_then(|page| page.get("endCursor"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let pulls = search
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(pull)
        .collect();
    Ok(Page {
        count: search
            .get("issueCount")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        after,
        pulls,
    })
}

fn pull(node: &Value) -> Option<Pull> {
    let mut events: Vec<Event> = node
        .pointer("/timelineItems/nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(event)
        .collect();
    events.sort_by_key(|event| event.at);
    Some(Pull {
        number: node.get("number").and_then(Value::as_u64)?,
        url: node
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        base: node
            .get("baseRefName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        open: node.get("state").and_then(Value::as_str) == Some("OPEN"),
        events,
    })
}

pub(crate) fn event(item: &Value) -> Option<Event> {
    let created = || item.get("createdAt").and_then(Value::as_str);
    let (kind, at) = match item.get("__typename").and_then(Value::as_str)? {
        "AddedToMergeQueueEvent" => (EventKind::Queued, created()?),
        "RemovedFromMergeQueueEvent" => {
            let reason = item.get("reason").and_then(Value::as_str).unwrap_or("");
            let kind = if reason.eq_ignore_ascii_case("failed_checks") {
                EventKind::Kicked
            } else if reason.eq_ignore_ascii_case("merged") {
                EventKind::LeftMerged
            } else {
                EventKind::Removed
            };
            (kind, created()?)
        }
        "MergedEvent" => (EventKind::Merged, created()?),
        "HeadRefForcePushedEvent" => (EventKind::Pushed, created()?),
        "PullRequestCommit" => (
            EventKind::Committed,
            item.pointer("/commit/committedDate")
                .and_then(Value::as_str)?,
        ),
        _ => return None,
    };
    Some(Event {
        at: parse_timestamp(at)?,
        kind,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    pub queued: u64,
    pub merged: u64,
    pub kicked: u64,
    pub removed: u64,
    pub still_queued: u64,
    pub unchanged: u64,
    pub skipped: u64,
}

impl Totals {
    pub fn percent(&self, count: u64) -> Option<String> {
        if self.queued == 0 {
            return None;
        }
        let tenths = (count * 1000 + self.queued / 2) / self.queued;
        Some(format!("{}.{}%", tenths / 10, tenths % 10))
    }
}

pub fn totals(pulls: &[Pull], from: SystemTime, to: SystemTime) -> Totals {
    let mut first_add: HashMap<&str, SystemTime> = HashMap::new();
    for pull in pulls {
        for event in pull.events.iter().filter(|e| e.kind == EventKind::Queued) {
            let first = first_add.entry(pull.base.as_str()).or_insert(event.at);
            *first = (*first).min(event.at);
        }
    }
    let inside = |at: SystemTime| at >= from && at < to;
    let mut totals = Totals::default();
    for pull in pulls {
        let mut unchanged = false;
        for (i, event) in pull.events.iter().enumerate() {
            if !inside(event.at) {
                continue;
            }
            match event.kind {
                EventKind::Queued => {
                    totals.queued += 1;
                    match stay_end(&pull.events, i) {
                        None if pull.open => totals.still_queued += 1,
                        None => totals.removed += 1,
                        Some(end) => match pull.events[end].kind {
                            EventKind::LeftMerged | EventKind::Merged => totals.merged += 1,
                            EventKind::Kicked => {
                                totals.kicked += 1;
                                unchanged |= merged_unchanged(&pull.events, i, end);
                            }
                            _ => totals.removed += 1,
                        },
                    }
                }
                EventKind::Merged
                    if first_add
                        .get(pull.base.as_str())
                        .is_some_and(|first| event.at >= *first)
                        && skipped_the_queue(&pull.events, i) =>
                {
                    totals.skipped += 1;
                }
                _ => {}
            }
        }
        totals.unchanged += u64::from(unchanged);
    }
    totals
}

fn stay_end(events: &[Event], add: usize) -> Option<usize> {
    events
        .iter()
        .enumerate()
        .skip(add + 1)
        .find(|(at, event)| {
            event.kind != EventKind::Committed
                || !events[at + 1..]
                    .iter()
                    .find(|next| !matches!(next.kind, EventKind::Committed | EventKind::Pushed))
                    .is_some_and(|next| {
                        matches!(
                            next.kind,
                            EventKind::Kicked | EventKind::Removed | EventKind::LeftMerged
                        )
                    })
        })
        .map(|(end, _)| end)
}

fn skipped_the_queue(events: &[Event], merge: usize) -> bool {
    let Some(add) = events[..merge]
        .iter()
        .rposition(|event| event.kind == EventKind::Queued)
    else {
        return true;
    };
    stay_end(events, add).is_some_and(|end| {
        end < merge
            && matches!(
                events[end].kind,
                EventKind::Kicked | EventKind::Removed | EventKind::Pushed | EventKind::Committed
            )
    })
}

fn kicked_adds(pull: &Pull) -> impl Iterator<Item = SystemTime> + '_ {
    pull.events
        .iter()
        .enumerate()
        .filter(|(_, event)| event.kind == EventKind::Queued)
        .filter(|(add, _)| {
            stay_end(&pull.events, *add)
                .is_some_and(|end| pull.events[end].kind == EventKind::Kicked)
        })
        .map(|(_, event)| event.at)
}

pub fn adds_at(pulls: &[Pull]) -> impl Iterator<Item = SystemTime> + '_ {
    pulls.iter().flat_map(|pull| {
        pull.events
            .iter()
            .filter(|event| event.kind == EventKind::Queued)
            .map(|event| event.at)
    })
}

pub fn kicks_at(pulls: &[Pull]) -> impl Iterator<Item = SystemTime> + '_ {
    pulls.iter().flat_map(kicked_adds)
}

fn merged_unchanged(events: &[Event], add: usize, kick: usize) -> bool {
    !events[add + 1..kick]
        .iter()
        .any(|event| event.kind == EventKind::Committed)
        && events
            .iter()
            .enumerate()
            .skip(kick + 1)
            .find(|(_, event)| {
                matches!(
                    event.kind,
                    EventKind::Merged | EventKind::Pushed | EventKind::Committed
                )
            })
            .is_some_and(|(merge, event)| {
                event.kind == EventKind::Merged && !skipped_the_queue(events, merge)
            })
}

pub fn last_kick(pulls: &[Pull], from: SystemTime, to: SystemTime) -> Option<&Pull> {
    pulls
        .iter()
        .flat_map(|pull| kicked_adds(pull).map(move |at| (at, pull)))
        .filter(|(at, _)| *at >= from && *at < to)
        .max_by_key(|(at, _)| *at)
        .map(|(_, pull)| pull)
}

const STEP_HOURS: [u64; 9] = [1, 3, 6, 12, 24, 48, 168, 336, 672];

pub fn step(span: Duration, columns: usize) -> Option<Duration> {
    STEP_HOURS
        .iter()
        .map(|hours| Duration::from_secs(hours * 3600))
        .find(|step| bars(span, *step) <= columns)
}

pub fn bars(span: Duration, step: Duration) -> usize {
    usize::try_from(span.as_secs().div_ceil(step.as_secs().max(1))).unwrap_or(usize::MAX)
}
