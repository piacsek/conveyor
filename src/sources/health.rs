use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};

use crate::crash;
use crate::model::health::{Page, Pull, parse_page};
use crate::sources::failure::{Failure, FailureKind};
use crate::sources::github::{Github, Variable};

pub const HEALTH_QUERY: &str = include_str!("queries/health.graphql");

const SEARCH_CAP: u64 = 1000;
const PAGE: u64 = 100;
const MAX_PAGES: usize = 10;
const SMALLEST_WINDOW: Duration = Duration::from_secs(60);
const CUT_SHORT: [&str; 7] = [
    "connection reset",
    "connection refused",
    "i/o timeout",
    "TLS handshake timeout",
    "unexpected EOF",
    "stream error",
    "Client.Timeout",
];
const WAIT_SLICE: Duration = Duration::from_secs(1);
const IN_FLIGHT: usize = 4;
const RATE_LIMIT_WAITS: [u64; 4] = [60, 120, 240, 300];
const DROPPED_WAITS: [u64; 3] = [2, 4, 8];

#[derive(Debug, Clone, Copy)]
struct Window {
    from: SystemTime,
    to: Option<SystemTime>,
}

impl Window {
    fn query(&self, repo: &str, until: Option<SystemTime>) -> String {
        let updated = match self.to {
            None => format!(">={}", stamp(self.from)),
            Some(to) => format!("{}..{}", stamp(self.from), stamp(to)),
        };
        let created = until
            .map(|until| format!(" created:<={}", stamp(until)))
            .unwrap_or_default();
        format!("repo:{repo} is:pr updated:{updated}{created}")
    }

    fn split(&self, now: SystemTime) -> Option<(Window, Window)> {
        let end = self.to.unwrap_or(now);
        let span = end.duration_since(self.from).ok()?;
        if span < SMALLEST_WINDOW {
            return None;
        }
        let middle = self.from + Duration::from_secs(span.as_secs() / 2);
        Some((
            Window {
                from: middle,
                to: self.to,
            },
            Window {
                from: self.from,
                to: Some(middle),
            },
        ))
    }
}

fn stamp(at: SystemTime) -> String {
    DateTime::<Utc>::from(at)
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub waiting: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub pulls: Vec<Pull>,
    pub whole: bool,
}

pub struct Search<'a> {
    pub repo: &'a str,
    pub since: SystemTime,
    pub until: Option<SystemTime>,
    pub now: SystemTime,
}

pub struct Pace<'a> {
    pub still_latest: &'a (dyn Fn() -> bool + Sync),
    pub wait: &'a (dyn Fn(Duration) + Sync),
    pub now: &'a (dyn Fn() -> SystemTime + Sync),
    pub rate_limit: &'a Mutex<RateLimit>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    until: Option<SystemTime>,
    wait: Duration,
    step: usize,
}

pub fn fetch_health(
    gh: &(impl Github + Sync),
    search: &Search,
    pace: &Pace,
    progress: &mut dyn FnMut(Progress),
) -> Result<Option<Found>, Failure> {
    let (jobs_tx, jobs) = mpsc::channel::<Job>();
    let jobs = Mutex::new(jobs);
    let (answers_tx, answers) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..IN_FLIGHT {
            let answers_tx = answers_tx.clone();
            let jobs = &jobs;
            thread::Builder::new()
                .name("health page".to_string())
                .spawn_scoped(scope, move || {
                    while let Some(job) = next_job(jobs) {
                        let answer = crash::catch(|| job.read(gh, search, pace))
                            .unwrap_or_else(|failure| Some(Err(failure)));
                        if answers_tx.send((job, answer)).is_err() {
                            return;
                        }
                    }
                })
                .expect("the health page thread starts");
        }
        drop(answers_tx);
        let mut reading = Reading::new(search, pace);
        let ended = reading.run(&jobs_tx, &answers, progress);
        drop(jobs_tx);
        ended.map(|read| {
            read.then(|| Found {
                pulls: reading.pulls.into_values().collect(),
                whole: !reading.capped,
            })
        })
    })
}

fn next_job(jobs: &Mutex<Receiver<Job>>) -> Option<Job> {
    jobs.lock().ok()?.recv().ok()
}

struct Job {
    window: Window,
    after: Option<String>,
    pages: usize,
    owed: usize,
    dropped: usize,
    wait: Duration,
    probe: bool,
    under: Option<SystemTime>,
}

impl Job {
    fn new(window: Window) -> Job {
        Job {
            window,
            after: None,
            pages: 0,
            owed: 1,
            dropped: 0,
            wait: Duration::ZERO,
            probe: false,
            under: None,
        }
    }

    fn read(
        &self,
        gh: &impl Github,
        search: &Search,
        pace: &Pace,
    ) -> Option<Result<Page, Failure>> {
        let mut left = self.wait;
        while !left.is_zero() {
            if !(pace.still_latest)() {
                return None;
            }
            let slice = left.min(WAIT_SLICE);
            (pace.wait)(slice);
            left -= slice;
        }
        if !(pace.still_latest)() {
            return None;
        }
        let query = self.window.query(search.repo, search.until);
        let mut vars = vec![("q", Variable::from(query.as_str()))];
        if let Some(cursor) = &self.after {
            vars.push(("after", Variable::from(cursor.as_str())));
        }
        Some(
            gh.graphql(HEALTH_QUERY, &vars)
                .and_then(|value| parse_page(&value).map_err(Failure::from)),
        )
    }
}

struct Reading<'a> {
    pace: &'a Pace<'a>,
    pending: Vec<Job>,
    pulls: BTreeMap<u64, Pull>,
    now: SystemTime,
    done: usize,
    owed: usize,
    in_flight: usize,
    limit: usize,
    probe: Option<Job>,
    held: Vec<Job>,
    waits: usize,
    step: usize,
    limited: bool,
    capped: bool,
}

impl<'a> Reading<'a> {
    fn new(search: &Search, pace: &'a Pace<'a>) -> Reading<'a> {
        let kept = *lock(pace.rate_limit);
        let now = (pace.now)();
        let longest = Duration::from_secs(RATE_LIMIT_WAITS[RATE_LIMIT_WAITS.len() - 1]);
        let long_over = kept
            .until
            .and_then(|until| now.duration_since(until).ok())
            .is_some_and(|over| over > longest);
        let mut first = Job::new(Window {
            from: search.since,
            to: None,
        });
        let left = kept
            .until
            .and_then(|until| until.duration_since(now).ok())
            .map(|left| left.min(kept.wait))
            .filter(|left| !left.is_zero());
        let (pending, probe, limit) = match left {
            Some(left) => {
                first.wait = left;
                first.probe = true;
                first.under = kept.until;
                (Vec::new(), Some(first), 1)
            }
            None => (vec![first], None, IN_FLIGHT),
        };
        Reading {
            pace,
            pending,
            pulls: BTreeMap::new(),
            now: search.now,
            done: 0,
            owed: 1,
            in_flight: 0,
            limit,
            probe,
            held: Vec::new(),
            waits: 0,
            step: if long_over { 0 } else { kept.step },
            limited: false,
            capped: false,
        }
    }

    fn waiting(&self) -> bool {
        self.probe.is_some() || !self.held.is_empty()
    }

    fn run(
        &mut self,
        jobs: &Sender<Job>,
        answers: &Receiver<(Job, Option<Result<Page, Failure>>)>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<bool, Failure> {
        let pace = self.pace;
        let mut ended: Result<bool, Failure> = Ok(true);
        if self.waiting() && (pace.still_latest)() {
            self.report(progress);
        }
        loop {
            while matches!(ended, Ok(true)) && self.in_flight < self.limit {
                let next = if self.waiting() {
                    self.probe.take()
                } else {
                    self.pending.pop()
                };
                let Some(job) = next else {
                    break;
                };
                if !(pace.still_latest)() || jobs.send(job).is_err() {
                    ended = Ok(false);
                    break;
                }
                self.in_flight += 1;
            }
            if self.in_flight == 0 {
                return ended;
            }
            let Ok((job, answer)) = answers.recv() else {
                return ended;
            };
            self.in_flight -= 1;
            let outcome = match answer {
                None => Ok(false),
                Some(Ok(page)) => {
                    self.take(job, page);
                    Ok(true)
                }
                Some(Err(failure)) => self.again(job, failure).map(|()| true),
            };
            if matches!(ended, Ok(true)) {
                ended = outcome;
                if matches!(ended, Ok(true)) {
                    self.report(progress);
                }
            }
        }
    }

    fn report(&self, progress: &mut dyn FnMut(Progress)) {
        progress(Progress {
            done: self.done,
            total: self.done + self.owed,
            waiting: self.waiting(),
        });
    }

    fn resume(&mut self) {
        self.pending.append(&mut self.held);
    }

    fn take(&mut self, job: Job, page: Page) {
        if job.probe {
            self.resume();
            if !self.limited {
                self.limit = IN_FLIGHT;
            }
        }
        let now = (self.pace.now)();
        let mut kept = lock(self.pace.rate_limit);
        if job.probe && kept.until == job.under {
            kept.until = None;
        }
        if job.probe || kept.until.is_none_or(|until| until <= now) {
            kept.step = 0;
        }
        drop(kept);
        self.done += 1;
        self.owed -= job.owed;
        let pages = job.pages + 1;
        let over = pages == 1 && page.count > SEARCH_CAP;
        let split = over.then(|| job.window.split(self.now)).flatten();
        self.capped |= over && split.is_none();
        if let Some((newer, older)) = split {
            self.pending.push(Job::new(older));
            self.pending.push(Job::new(newer));
            self.owed += 2;
            return;
        }
        let owed = usize::try_from(page.count.div_ceil(PAGE))
            .unwrap_or(MAX_PAGES)
            .clamp(1, MAX_PAGES);
        self.pulls
            .extend(page.pulls.into_iter().map(|pull| (pull.number, pull)));
        if let Some(cursor) = page.after.filter(|_| pages < MAX_PAGES) {
            let left = owed.saturating_sub(pages).max(1);
            self.pending.push(Job {
                after: Some(cursor),
                pages,
                owed: left,
                ..Job::new(job.window)
            });
            self.owed += left;
        }
    }

    fn again(&mut self, mut job: Job, failure: Failure) -> Result<(), Failure> {
        let probe = job.probe;
        job.probe = false;
        job.wait = Duration::ZERO;
        if failure.kind() == FailureKind::RateLimited {
            self.limit = 1;
            self.limited = true;
            if self.waiting() && !probe {
                self.held.push(job);
                return Ok(());
            }
            let wait =
                Duration::from_secs(RATE_LIMIT_WAITS[self.step.min(RATE_LIMIT_WAITS.len() - 1)]);
            self.step += 1;
            let until = Some((self.pace.now)() + wait);
            *lock(self.pace.rate_limit) = RateLimit {
                until,
                wait,
                step: self.step,
            };
            job.under = until;
            if self.waits == RATE_LIMIT_WAITS.len() {
                return Err(failure);
            }
            self.waits += 1;
            job.wait = wait;
            job.probe = true;
            self.probe = Some(job);
            return Ok(());
        }
        if probe {
            self.resume();
        }
        if !dropped(&failure) {
            return Err(failure);
        }
        let wait = DROPPED_WAITS.get(job.dropped).ok_or(failure)?;
        job.dropped += 1;
        job.wait = Duration::from_secs(*wait);
        job.probe = probe;
        self.pending.push(job);
        Ok(())
    }
}

fn lock(rate_limit: &Mutex<RateLimit>) -> MutexGuard<'_, RateLimit> {
    rate_limit.lock().unwrap_or_else(PoisonError::into_inner)
}

fn dropped(failure: &Failure) -> bool {
    let message = failure.message();
    matches!(failure.kind(), FailureKind::Offline | FailureKind::TimedOut)
        || CUT_SHORT.iter().any(|cut| message.contains(cut))
        || message.match_indices("HTTP 5").any(|(at, _)| {
            message[at + 6..]
                .chars()
                .take_while(char::is_ascii_digit)
                .count()
                == 2
        })
}
