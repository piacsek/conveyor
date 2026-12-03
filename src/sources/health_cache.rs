use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::model::health::{Event, EventKind, Pull};
use crate::model::prs::parse_timestamp;
use crate::sources::failure::Failure;
use crate::sources::github::Github;
use crate::sources::health::{Pace, Progress, Search, fetch_health};

const VERSION: u32 = 1;
const MARGIN: Duration = Duration::from_secs(24 * 3600);

pub fn root(xdg_cache_home: Option<PathBuf>, home: &Path) -> Option<PathBuf> {
    let base = xdg_cache_home
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.is_absolute().then(|| home.join(".cache")))?;
    Some(base.join("conveyor").join("health"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    year: i32,
    month: u32,
}

impl Month {
    pub fn of(at: SystemTime) -> Month {
        let date = DateTime::<Utc>::from(at).date_naive();
        Month {
            year: date.year(),
            month: date.month(),
        }
    }

    pub fn start(self) -> SystemTime {
        let secs = NaiveDate::from_ymd_opt(self.year, self.month, 1)
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|start| start.and_utc().timestamp())
            .unwrap_or_default();
        UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or_default())
    }

    pub fn next(self) -> Month {
        if self.month == 12 {
            Month {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Month {
                month: self.month + 1,
                ..self
            }
        }
    }

    pub fn end(self) -> SystemTime {
        self.next().start()
    }

    fn holds(self, at: SystemTime) -> bool {
        at >= self.start() && at < self.end()
    }

    fn name(self) -> String {
        format!("{:04}-{:02}.json", self.year, self.month)
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    pulls: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    number: u64,
    events: Vec<Stamp>,
}

#[derive(Serialize, Deserialize)]
struct Stamp {
    kind: Kind,
    at: String,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Queued,
    Kicked,
    Removed,
    LeftMerged,
    Merged,
    Pushed,
}

impl From<EventKind> for Kind {
    fn from(kind: EventKind) -> Kind {
        match kind {
            EventKind::Queued => Kind::Queued,
            EventKind::Kicked => Kind::Kicked,
            EventKind::Removed => Kind::Removed,
            EventKind::LeftMerged => Kind::LeftMerged,
            EventKind::Merged => Kind::Merged,
            EventKind::Pushed => Kind::Pushed,
        }
    }
}

impl From<Kind> for EventKind {
    fn from(kind: Kind) -> EventKind {
        match kind {
            Kind::Queued => EventKind::Queued,
            Kind::Kicked => EventKind::Kicked,
            Kind::Removed => EventKind::Removed,
            Kind::LeftMerged => EventKind::LeftMerged,
            Kind::Merged => EventKind::Merged,
            Kind::Pushed => EventKind::Pushed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HealthCache {
    root: PathBuf,
}

impl HealthCache {
    pub fn new(root: PathBuf) -> HealthCache {
        HealthCache { root }
    }

    pub fn load(&self, repo: &str, month: Month) -> Option<Vec<Pull>> {
        let text = fs::read(self.dir(repo)?.join(month.name())).ok()?;
        let file: File = serde_json::from_slice(&text).ok()?;
        if file.version != VERSION {
            return None;
        }
        file.pulls
            .into_iter()
            .map(|entry| {
                let events = entry
                    .events
                    .into_iter()
                    .map(|stamp| {
                        Some(Event {
                            at: parse_timestamp(&stamp.at)?,
                            kind: stamp.kind.into(),
                        })
                    })
                    .collect::<Option<Vec<Event>>>()?;
                Some(Pull {
                    number: entry.number,
                    url: link(repo, entry.number),
                    events,
                })
            })
            .collect()
    }

    pub fn store(&self, repo: &str, month: Month, pulls: &[Pull]) {
        let Some(dir) = self.dir(repo) else {
            return;
        };
        let pulls = pulls
            .iter()
            .filter_map(|pull| {
                let events: Vec<Stamp> = pull
                    .events
                    .iter()
                    .filter(|event| month.holds(event.at))
                    .map(|event| Stamp {
                        kind: event.kind.into(),
                        at: DateTime::<Utc>::from(event.at)
                            .to_rfc3339_opts(SecondsFormat::AutoSi, true),
                    })
                    .collect();
                (!events.is_empty()).then_some(Entry {
                    number: pull.number,
                    events,
                })
            })
            .collect();
        let Ok(text) = serde_json::to_vec(&File {
            version: VERSION,
            pulls,
        }) else {
            return;
        };
        if DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .is_err()
        {
            return;
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(dir.join(month.name()));
        if let Ok(mut file) = file {
            let _ = file.write_all(&text);
        }
    }

    pub fn forget(&self, repo: &str, from: SystemTime, to: SystemTime) {
        let Some(dir) = self.dir(repo) else {
            return;
        };
        let mut month = Month::of(from);
        while month.start() < to {
            let _ = fs::remove_file(dir.join(month.name()));
            month = month.next();
        }
    }

    fn dir(&self, repo: &str) -> Option<PathBuf> {
        let (owner, name) = repo.split_once('/')?;
        let plain = |part: &str| {
            !part.is_empty() && part != "." && part != ".." && !part.contains(['/', '\\'])
        };
        (plain(owner) && plain(name)).then(|| self.root.join(owner).join(name))
    }
}

fn link(repo: &str, number: u64) -> String {
    format!("https://github.com/{repo}/pull/{number}")
}

pub fn read_cached(
    gh: &(impl Github + Sync),
    cache: Option<&HealthCache>,
    search: &Search,
    pace: &Pace,
    progress: &mut dyn FnMut(Progress),
) -> Result<Option<Vec<Pull>>, Failure> {
    let Some(cache) = cache else {
        return fetch_health(gh, search, pace, progress)
            .map(|found| found.map(|found| found.pulls));
    };
    let repo = search.repo;
    let closed = |month: Month| month.end() + MARGIN <= search.now;
    let end = search.until.unwrap_or(search.now);
    let first = Month::of(search.since);
    let mut month = first;
    let mut pulls = Vec::new();
    while month.start() < end && closed(month) {
        let Some(cached) = cache.load(repo, month) else {
            break;
        };
        pulls.extend(cached);
        month = month.next();
    }
    if month.start() >= end {
        return Ok(Some(merge(pulls, Vec::new())));
    }
    let from = if month == first && !closed(month) {
        search.since
    } else {
        month.start()
    };
    let until = search.until.map(|until| {
        let last = Month::of(until - Duration::from_secs(1));
        if closed(last) { last.end() } else { until }
    });
    let live = Search {
        repo,
        since: from,
        until,
        now: search.now,
    };
    let mut last = Progress {
        done: 0,
        total: 0,
        waiting: false,
    };
    let Some(found) = fetch_health(gh, &live, pace, &mut |step| {
        last = step;
        progress(step);
    })?
    else {
        return Ok(None);
    };
    let months: Vec<Month> =
        std::iter::successors(Some(Month::of(from)), |month| Some(month.next()))
            .take_while(|month| closed(*month) && until.is_none_or(|until| month.end() <= until))
            .collect();
    if !found.whole || months.is_empty() {
        return Ok(Some(merge(pulls, found.pulls)));
    }
    let moved = Search {
        repo,
        since: search.now,
        until,
        now: (pace.now)(),
    };
    let caught = fetch_health(gh, &moved, pace, &mut |step| {
        progress(Progress {
            done: last.done + step.done,
            total: last.done + step.total,
            waiting: step.waiting,
        });
    });
    let read = merge(found.pulls, Vec::new());
    let read = match caught {
        Ok(Some(caught)) if caught.whole => {
            let read = merge(read, caught.pulls);
            for month in months {
                cache.store(repo, month, &read);
            }
            read
        }
        _ => read,
    };
    Ok(Some(merge(pulls, read)))
}

fn merge(cached: Vec<Pull>, live: Vec<Pull>) -> Vec<Pull> {
    let mut pulls: BTreeMap<u64, Pull> = BTreeMap::new();
    for pull in cached.into_iter().chain(live) {
        match pulls.get_mut(&pull.number) {
            Some(kept) => {
                kept.url = pull.url;
                for event in pull.events {
                    if !kept.events.contains(&event) {
                        kept.events.push(event);
                    }
                }
                kept.events.sort_by_key(|event| event.at);
            }
            None => {
                pulls.insert(pull.number, pull);
            }
        }
    }
    pulls.into_values().collect()
}
