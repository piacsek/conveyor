use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use serde_json::Value;

use crate::model::prs::parse_timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    Today,
    Week,
    Month,
    Quarter,
    Year,
    LastYear,
}

impl Period {
    pub const ALL: [Period; 6] = [
        Period::Today,
        Period::Week,
        Period::Month,
        Period::Quarter,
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
            Period::Quarter => "this quarter",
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
            Period::Quarter => january + Months::new(today.month0() / 3 * 3),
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
            Period::Quarter => first + Months::new(3),
            Period::Year | Period::LastYear => first + Months::new(12),
        };
        instant(next, offset_secs)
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
            EventKind::Pushed,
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

const BESIDE: Duration = Duration::from_secs(5 * 60);

pub fn totals(pulls: &[Pull], from: SystemTime, to: SystemTime) -> Totals {
    let first_add = pulls
        .iter()
        .flat_map(|pull| &pull.events)
        .filter(|event| event.kind == EventKind::Queued)
        .map(|event| event.at)
        .min();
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
                    let after = &pull.events[i + 1..];
                    match after.iter().position(|event| event.kind.ends_a_stay()) {
                        None => totals.still_queued += 1,
                        Some(end) => match after[end].kind {
                            EventKind::LeftMerged => totals.merged += 1,
                            EventKind::Kicked => {
                                totals.kicked += 1;
                                unchanged |= merged_unchanged(&after[end + 1..]);
                            }
                            _ => totals.removed += 1,
                        },
                    }
                }
                EventKind::Merged
                    if first_add.is_some_and(|first| event.at >= first)
                        && !left_merged_beside(&pull.events, event.at) =>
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

impl EventKind {
    fn ends_a_stay(self) -> bool {
        matches!(
            self,
            EventKind::LeftMerged | EventKind::Kicked | EventKind::Removed
        )
    }
}

fn left_merged_beside(events: &[Event], merged: SystemTime) -> bool {
    events.iter().any(|event| {
        event.kind == EventKind::LeftMerged
            && event
                .at
                .duration_since(merged)
                .or_else(|_| merged.duration_since(event.at))
                .is_ok_and(|gap| gap <= BESIDE)
    })
}

fn merged_unchanged(after: &[Event]) -> bool {
    after
        .iter()
        .find(|event| matches!(event.kind, EventKind::Merged | EventKind::Pushed))
        .is_some_and(|event| event.kind == EventKind::Merged)
}

pub fn last_kick(pulls: &[Pull], from: SystemTime, to: SystemTime) -> Option<&Pull> {
    pulls
        .iter()
        .flat_map(|pull| pull.events.iter().map(move |event| (event, pull)))
        .filter(|(event, _)| event.kind == EventKind::Kicked && event.at >= from && event.at < to)
        .max_by_key(|(event, _)| event.at)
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
