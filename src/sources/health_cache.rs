use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::model::health::{Event, EventKind, Pull};
use crate::model::prs::parse_timestamp;
use crate::sources::failure::Failure;
use crate::sources::github::Github;
use crate::sources::health::{Pace, Progress, Search, fetch_health};

const VERSION: u32 = 4;
const MARGIN: Duration = Duration::from_secs(24 * 3600);
const MOVED_MARGIN: Duration = Duration::from_secs(5 * 60);
const SETTLE: Duration = Duration::from_secs(7 * 24 * 3600);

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
    base: String,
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
    Committed,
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
            EventKind::Committed => Kind::Committed,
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
            Kind::Committed => EventKind::Committed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HealthCache {
    root: PathBuf,
    writing: Arc<Mutex<()>>,
}

impl HealthCache {
    pub fn new(root: PathBuf) -> HealthCache {
        HealthCache {
            root,
            writing: Arc::default(),
        }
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
                    base: entry.base,
                    open: false,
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
            .filter(|pull| pull.events.iter().any(|event| month.holds(event.at)))
            .map(|pull| Entry {
                number: pull.number,
                base: pull.base.clone(),
                events: pull
                    .events
                    .iter()
                    .map(|event| Stamp {
                        kind: event.kind.into(),
                        at: DateTime::<Utc>::from(event.at)
                            .to_rfc3339_opts(SecondsFormat::AutoSi, true),
                    })
                    .collect(),
            })
            .collect();
        let Ok(text) = serde_json::to_vec(&File {
            version: VERSION,
            pulls,
        }) else {
            return;
        };
        if !self.writable(repo) {
            return;
        }
        let temp = dir.join(format!("{}.{}.tmp", month.name(), std::process::id()));
        let _ = fs::remove_file(&temp);
        let written = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
            .and_then(|mut file| file.write_all(&text));
        if written.is_err() || fs::rename(&temp, dir.join(month.name())).is_err() {
            let _ = fs::remove_file(&temp);
        }
    }

    pub fn forget(&self, repo: &str, from: SystemTime, to: SystemTime) {
        let Some(dir) = self.dir(repo) else {
            return;
        };
        let _writing = self.writing.lock();
        let mut month = Month::of(from);
        while month.start() < to {
            let _ = fs::remove_file(dir.join(month.name()));
            month = month.next();
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().ends_with(".tmp") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn writable(&self, repo: &str) -> bool {
        self.dir(repo).is_some_and(|dir| {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)
                .is_ok()
        })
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
) -> Result<Option<Cached>, Failure> {
    let Some(cache) = cache else {
        return fetch_health(gh, search, pace, progress).map(|found| {
            found.map(|found| Cached {
                pulls: found.pulls,
                keep: None,
            })
        });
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
        return Ok(Some(Cached {
            pulls: merge(pulls, Vec::new()),
            keep: None,
        }));
    }
    let widen = closed(month) && month.end() + SETTLE <= search.now && cache.writable(repo);
    let from = if month == first && !widen {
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
    let Some(found) = fetch_health(gh, &live, pace, progress)? else {
        return Ok(None);
    };
    let months: Vec<Month> =
        std::iter::successors(Some(Month::of(from)), |month| Some(month.next()))
            .skip_while(|month| month.start() < from)
            .take_while(|month| closed(*month) && until.is_none_or(|until| month.end() <= until))
            .collect();
    let read = merge(found.pulls, Vec::new());
    let keep = (found.whole && !months.is_empty() && cache.writable(repo)).then(|| Keep {
        cache: cache.clone(),
        repo: repo.to_string(),
        since: search.now,
        until,
        months,
        read: read.clone(),
    });
    Ok(Some(Cached {
        pulls: merge(pulls, read),
        keep,
    }))
}

#[derive(Debug)]
pub struct Cached {
    pub pulls: Vec<Pull>,
    pub keep: Option<Keep>,
}

#[derive(Debug)]
pub struct Keep {
    cache: HealthCache,
    repo: String,
    since: SystemTime,
    until: Option<SystemTime>,
    months: Vec<Month>,
    read: Vec<Pull>,
}

impl Keep {
    pub fn write(self, gh: &(impl Github + Sync), pace: &Pace) {
        let moved = Search {
            repo: &self.repo,
            since: self.since - MOVED_MARGIN,
            until: self.until,
            now: (pace.now)(),
        };
        let Ok(Some(caught)) = fetch_health(gh, &moved, pace, &mut |_| {}) else {
            return;
        };
        if !caught.whole {
            return;
        }
        let read = merge(self.read, caught.pulls);
        let now = (pace.now)();
        let _writing = self.cache.writing.lock();
        if !(pace.still_latest)() {
            return;
        }
        for month in self.months {
            if month.end() + SETTLE <= now || settled(month, &read) {
                self.cache.store(&self.repo, month, &read);
            }
        }
    }
}

fn settled(month: Month, pulls: &[Pull]) -> bool {
    pulls.iter().filter(|pull| pull.open).all(|pull| {
        pull.events.iter().enumerate().all(|(i, event)| {
            let after = &pull.events[i + 1..];
            !month.holds(event.at)
                || match event.kind {
                    EventKind::Queued => after.iter().any(|next| next.kind != EventKind::Committed),
                    EventKind::Kicked => after.iter().any(|next| {
                        matches!(
                            next.kind,
                            EventKind::Merged | EventKind::Pushed | EventKind::Committed
                        )
                    }),
                    _ => true,
                }
        })
    })
}

fn merge(cached: Vec<Pull>, live: Vec<Pull>) -> Vec<Pull> {
    let mut pulls: BTreeMap<u64, Pull> = BTreeMap::new();
    for pull in cached.into_iter().chain(live) {
        match pulls.get_mut(&pull.number) {
            Some(kept) => {
                kept.url = pull.url;
                kept.base = pull.base;
                kept.open = pull.open;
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
