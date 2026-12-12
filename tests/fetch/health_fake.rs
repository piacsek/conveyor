use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use conveyor::config::{MergeMethod, UpdateMethod};
use conveyor::model::health::Pull;
use conveyor::model::prs::{BranchUpdate, PrState, StatusChange};
use conveyor::sources::failure::Failure;
use conveyor::sources::github::{Github, Variable};
use conveyor::sources::health::{HEALTH_QUERY, Pace, Progress, RateLimit, Search, fetch_health};
use serde_json::{Value, json};

pub const NOW: u64 = 1_800_000_000;
pub const SINCE: &str = "2027-01-15T00:00:00+00:00";
pub const MID: &str = "2027-01-15T04:00:00+00:00";
pub const HOLD: Duration = Duration::from_millis(250);
pub const NETWORK_DOWN: &str =
    "Post \"https://api.github.com/graphql\": dial tcp 140.82.114.6:443: connect: network is down";
pub const RATE_LIMITED: &str = "GraphQL: API rate limit exceeded for user ID 1.";

type Answer = Box<dyn Fn(&str, Option<&str>) -> Result<Value, Failure> + Send + Sync>;

pub struct Searches {
    pub asked: Mutex<Vec<(String, Option<String>)>>,
    pub threads: Mutex<Vec<Option<String>>>,
    answer: Answer,
    flight: Mutex<Flight>,
    arrived: Condvar,
    hold: Option<(usize, Duration)>,
}

#[derive(Default)]
struct Flight {
    now: usize,
    peaks: Vec<usize>,
}

impl Searches {
    pub fn new(
        answer: impl Fn(&str, Option<&str>) -> Result<Value, Failure> + Send + Sync + 'static,
    ) -> Self {
        Self {
            asked: Mutex::default(),
            threads: Mutex::default(),
            answer: Box::new(answer),
            flight: Mutex::default(),
            arrived: Condvar::new(),
            hold: None,
        }
    }

    pub fn holding_until(mut self, calls: usize, at_most: Duration) -> Self {
        self.hold = Some((calls, at_most));
        self
    }

    pub fn queries(&self) -> Vec<String> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .map(|(q, _)| q.clone())
            .collect()
    }

    pub fn peak(&self) -> usize {
        self.flight
            .lock()
            .unwrap()
            .peaks
            .iter()
            .copied()
            .max()
            .unwrap_or_default()
    }

    fn arrive(&self) {
        let mut flight = self.flight.lock().unwrap();
        flight.now += 1;
        let now = flight.now;
        flight.peaks.push(now);
        self.arrived.notify_all();
        if let Some((calls, at_most)) = self.hold {
            drop(
                self.arrived
                    .wait_timeout_while(flight, at_most, |flight| flight.now < calls)
                    .unwrap(),
            );
        }
    }

    fn leave(&self) {
        self.flight.lock().unwrap().now -= 1;
    }
}

fn text<'a>(vars: &'a [(&str, Variable)], name: &str) -> Option<&'a str> {
    vars.iter().find_map(|(key, value)| match value {
        Variable::Text(text) if *key == name => Some(text.as_str()),
        _ => None,
    })
}

impl Github for Searches {
    fn graphql(&self, query: &str, vars: &[(&str, Variable)]) -> Result<Value, Failure> {
        assert_eq!(query, HEALTH_QUERY);
        let q = text(vars, "q").unwrap_or_default().to_string();
        let after = text(vars, "after").map(str::to_string);
        self.asked.lock().unwrap().push((q.clone(), after.clone()));
        self.threads
            .lock()
            .unwrap()
            .push(std::thread::current().name().map(str::to_string));
        self.arrive();
        let answer = (self.answer)(&q, after.as_deref());
        self.leave();
        answer
    }

    fn rest(&self, _: &str) -> Result<Value, Failure> {
        Err("no rest".to_string().into())
    }

    fn current_repo(&self) -> Result<String, Failure> {
        Err("no repo".to_string().into())
    }

    fn log_failed(&self, _: &str, _: u64, _: u64) -> Result<String, Failure> {
        Err("no log".to_string().into())
    }

    fn rerun_failed(&self, _: &str, _: u64) -> Result<(), Failure> {
        Err("no rerun".to_string().into())
    }

    fn merge(&self, _: &str, _: u64, _: MergeMethod, _: &str) -> Result<(), Failure> {
        Err("no merge".to_string().into())
    }

    fn update_branch(&self, _: &str, _: u64, _: UpdateMethod) -> Result<BranchUpdate, Failure> {
        Err("no update".to_string().into())
    }

    fn change_status(&self, _: &str, _: u64, _: &StatusChange) -> Result<(), Failure> {
        Err("no status".to_string().into())
    }

    fn checkout(&self, _: &str, _: u64, _: Option<&Path>) -> Result<(), Failure> {
        Err("no checkout".to_string().into())
    }

    fn pr_state(&self, _: &str, _: u64) -> Result<PrState, Failure> {
        Err("no state".to_string().into())
    }
}

pub struct Fetched {
    pub result: Result<Option<Vec<Pull>>, Failure>,
    pub whole: bool,
    pub progress: Vec<Progress>,
    pub waits: Vec<Duration>,
}

pub fn fetch(gh: &Searches, since: SystemTime, until: Option<SystemTime>) -> Fetched {
    fetch_watching(gh, since, until, &|| true, &|_| {}, &|_| {})
}

pub fn fetch_watching(
    gh: &Searches,
    since: SystemTime,
    until: Option<SystemTime>,
    still_latest: &(dyn Fn() -> bool + Sync),
    on_wait: &(dyn Fn(Duration) + Sync),
    on_progress: &dyn Fn(Progress),
) -> Fetched {
    let kept = Kept::new();
    fetch_kept(gh, &kept, since, until, still_latest, on_wait, on_progress)
}

pub struct Kept {
    pub rate_limit: Mutex<RateLimit>,
    clock: Mutex<SystemTime>,
}

impl Kept {
    pub fn new() -> Self {
        Self {
            rate_limit: Mutex::default(),
            clock: Mutex::new(at(NOW)),
        }
    }

    pub fn pass(&self, time: Duration) {
        *self.clock.lock().unwrap() += time;
    }

    pub fn rewind(&self, time: Duration) {
        *self.clock.lock().unwrap() -= time;
    }

    pub fn now(&self) -> SystemTime {
        *self.clock.lock().unwrap()
    }
}

pub fn fetch_after(
    gh: &Searches,
    kept: &Kept,
    still_latest: &(dyn Fn() -> bool + Sync),
) -> Fetched {
    fetch_kept(gh, kept, midnight(), None, still_latest, &|_| {}, &|_| {})
}

pub fn fetch_kept(
    gh: &Searches,
    kept: &Kept,
    since: SystemTime,
    until: Option<SystemTime>,
    still_latest: &(dyn Fn() -> bool + Sync),
    on_wait: &(dyn Fn(Duration) + Sync),
    on_progress: &dyn Fn(Progress),
) -> Fetched {
    let waits = Mutex::new(Vec::new());
    let mut progress = Vec::new();
    let result = fetch_health(
        gh,
        &Search {
            repo: "acme/webapp",
            since,
            until,
            now: kept.now(),
        },
        &Pace {
            still_latest,
            wait: &|wait| {
                waits.lock().unwrap().push(wait);
                kept.pass(wait);
                on_wait(wait);
            },
            now: &|| kept.now(),
            rate_limit: &kept.rate_limit,
        },
        &mut |step| {
            progress.push(step);
            on_progress(step);
        },
    );
    let whole = matches!(&result, Ok(Some(found)) if found.whole);
    Fetched {
        result: result.map(|found| found.map(|found| found.pulls)),
        whole,
        progress,
        waits: waits.into_inner().unwrap(),
    }
}

pub fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

pub fn midnight() -> SystemTime {
    at(NOW - NOW % 86_400)
}

pub fn page(count: u64, after: Option<&str>, numbers: &[u64]) -> Value {
    let nodes: Vec<Value> = numbers
        .iter()
        .map(|number| {
            json!({"number": number, "url": format!("https://github.com/acme/webapp/pull/{number}"),
                "timelineItems": {"nodes": []}})
        })
        .collect();
    json!({"data": {"search": {"issueCount": count,
        "pageInfo": {"hasNextPage": after.is_some(), "endCursor": after},
        "nodes": nodes}}})
}

pub fn eight_windows(fails: impl Fn(usize) -> Option<Failure> + Send + Sync + 'static) -> Searches {
    let calls = AtomicUsize::new(0);
    Searches::new(move |_, _| {
        let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(failure) = fails(call) {
            return Err(failure);
        }
        let splits = if call > 1 && fails(1).is_some() { 8 } else { 7 };
        if call <= splits {
            Ok(page(1500, None, &[]))
        } else {
            Ok(page(1, None, &[u64::try_from(call).unwrap()]))
        }
    })
}

pub fn until_set(flag: &AtomicBool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !flag.load(Ordering::SeqCst) && Instant::now() < until {
        std::thread::yield_now();
    }
}

pub fn total(waits: &[Duration]) -> Duration {
    waits.iter().sum()
}

pub fn newer() -> String {
    format!("repo:acme/webapp is:pr updated:>={MID}")
}

pub fn older() -> String {
    format!("repo:acme/webapp is:pr updated:{SINCE}..{MID}")
}

pub fn read(done: usize, total: usize) -> Progress {
    Progress {
        done,
        total,
        waiting: false,
    }
}

pub fn waiting(done: usize, total: usize) -> Progress {
    Progress {
        done,
        total,
        waiting: true,
    }
}
