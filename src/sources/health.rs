use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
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
pub enum Progress {
    Read(usize, usize),
    Waiting,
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
}

pub fn fetch_health(
    gh: &(impl Github + Sync),
    search: &Search,
    pace: &Pace,
    progress: &mut dyn FnMut(Progress),
) -> Result<Option<Vec<Pull>>, Failure> {
    let (jobs_tx, jobs) = mpsc::channel::<Job>();
    let jobs = Mutex::new(jobs);
    let (answers_tx, answers) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..IN_FLIGHT {
            let answers_tx = answers_tx.clone();
            let jobs = &jobs;
            scope.spawn(move || {
                while let Some(job) = next_job(jobs) {
                    let answer = crash::catch(|| job.read(gh, search, pace))
                        .unwrap_or_else(|failure| Some(Err(failure)));
                    if answers_tx.send((job, answer)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(answers_tx);
        let mut reading = Reading::new(search);
        let ended = reading.run(&jobs_tx, &answers, pace, progress);
        drop(jobs_tx);
        ended.map(|read| read.then(|| reading.pulls.into_values().collect()))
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
    limited: usize,
    dropped: usize,
    wait: Duration,
    held: bool,
}

impl Job {
    fn new(window: Window) -> Job {
        Job {
            window,
            after: None,
            pages: 0,
            owed: 1,
            limited: 0,
            dropped: 0,
            wait: Duration::ZERO,
            held: false,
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

struct Reading {
    pending: Vec<Job>,
    pulls: BTreeMap<u64, Pull>,
    now: SystemTime,
    done: usize,
    owed: usize,
    in_flight: usize,
    limit: usize,
    held: usize,
}

impl Reading {
    fn new(search: &Search) -> Reading {
        Reading {
            pending: vec![Job::new(Window {
                from: search.since,
                to: None,
            })],
            pulls: BTreeMap::new(),
            now: search.now,
            done: 0,
            owed: 1,
            in_flight: 0,
            limit: IN_FLIGHT,
            held: 0,
        }
    }

    fn run(
        &mut self,
        jobs: &Sender<Job>,
        answers: &Receiver<(Job, Option<Result<Page, Failure>>)>,
        pace: &Pace,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<bool, Failure> {
        let mut ended: Result<bool, Failure> = Ok(true);
        loop {
            while matches!(ended, Ok(true)) && self.in_flight < self.limit {
                let Some(job) = self.pending.pop() else {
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
                    self.take(job, page, progress);
                    Ok(true)
                }
                Some(Err(failure)) => self.again(job, failure, progress).map(|()| true),
            };
            if matches!(ended, Ok(true)) {
                ended = outcome;
            }
        }
    }

    fn take(&mut self, job: Job, page: Page, progress: &mut dyn FnMut(Progress)) {
        self.release(&job);
        self.done += 1;
        self.owed -= job.owed;
        let pages = job.pages + 1;
        let split = (pages == 1 && page.count > SEARCH_CAP)
            .then(|| job.window.split(self.now))
            .flatten();
        if let Some((newer, older)) = split {
            self.pending.push(Job::new(older));
            self.pending.push(Job::new(newer));
            self.owed += 2;
        } else {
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
        progress(Progress::Read(self.done, self.done + self.owed));
        if self.held > 0 {
            progress(Progress::Waiting);
        }
    }

    fn release(&mut self, job: &Job) {
        if job.held {
            self.held -= 1;
        }
    }

    fn again(
        &mut self,
        mut job: Job,
        failure: Failure,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<(), Failure> {
        self.release(&job);
        job.held = false;
        if failure.kind() == FailureKind::RateLimited {
            let wait = RATE_LIMIT_WAITS.get(job.limited).ok_or(failure)?;
            job.limited += 1;
            job.wait = Duration::from_secs(*wait);
            job.held = true;
            self.held += 1;
            self.limit = 1;
            progress(Progress::Waiting);
        } else if dropped(&failure) {
            let wait = DROPPED_WAITS.get(job.dropped).ok_or(failure)?;
            job.dropped += 1;
            job.wait = Duration::from_secs(*wait);
        } else {
            return Err(failure);
        }
        self.pending.push(job);
        Ok(())
    }
}

fn dropped(failure: &Failure) -> bool {
    let message = failure.message();
    matches!(failure.kind(), FailureKind::Offline | FailureKind::TimedOut)
        || message.contains("connection reset")
        || message.contains("connection refused")
        || message.match_indices("HTTP 5").any(|(at, _)| {
            message[at + 6..]
                .chars()
                .take_while(char::is_ascii_digit)
                .count()
                == 2
        })
}
