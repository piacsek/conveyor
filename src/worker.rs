use std::io;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, SystemTime};

use crate::app::{
    CheckoutTarget, CompareAsk, HealthAsked, HealthKey, HotAsk, Input, MemoryAsk, MergeTarget,
    News, StatusTarget, SyncTarget, UpdateTarget, UsageAsk,
};
use crate::crash;
use crate::sources::failure::Failure;
use crate::sources::github::Github;
use crate::sources::health::{Pace, RateLimit, Search};
use crate::sources::health_cache::{Cached, HealthCache, Keep, read_cached};
use crate::sources::newrelic::Newrelic;

pub trait Task: Clone + Send + 'static {
    const WORKER: &'static str;

    fn crashed(self, failure: Failure) -> Input;
}

impl Task for (String, u64) {
    const WORKER: &'static str = "jobs";

    fn crashed(self, failure: Failure) -> Input {
        Input::Jobs(self.1, Err(failure))
    }
}

impl Task for (String, u64, u64) {
    const WORKER: &'static str = "log";

    fn crashed(self, failure: Failure) -> Input {
        Input::Log(self.2, Err(failure))
    }
}

impl Task for (String, Vec<u64>) {
    const WORKER: &'static str = "rerun";

    fn crashed(self, failure: Failure) -> Input {
        Input::Rerun(
            self.1
                .into_iter()
                .map(|run_id| (run_id, Err(failure.clone())))
                .collect(),
        )
    }
}

impl Task for MergeTarget {
    const WORKER: &'static str = "merge";

    fn crashed(self, failure: Failure) -> Input {
        Input::Merged(self, Err(failure))
    }
}

impl Task for UpdateTarget {
    const WORKER: &'static str = "update";

    fn crashed(self, failure: Failure) -> Input {
        Input::BranchUpdated(self, Err(failure))
    }
}

impl Task for StatusTarget {
    const WORKER: &'static str = "status";

    fn crashed(self, failure: Failure) -> Input {
        Input::StatusChanged(self, Err(failure))
    }
}

impl Task for CheckoutTarget {
    const WORKER: &'static str = "checkout";

    fn crashed(self, failure: Failure) -> Input {
        Input::CheckedOut(self, Err(failure))
    }
}

impl Task for SyncTarget {
    const WORKER: &'static str = "sync";

    fn crashed(self, failure: Failure) -> Input {
        Input::Synced(self, Err(failure))
    }
}

impl Task for CompareAsk {
    const WORKER: &'static str = "compare";

    fn crashed(self, failure: Failure) -> Input {
        Input::Compared(self, Err(failure))
    }
}

pub fn read_memory(newrelic: &impl Newrelic, ask: MemoryAsk, latest: &Mutex<Option<u64>>) -> Input {
    if !latest
        .lock()
        .is_ok_and(|newest| *newest == Some(ask.serial))
    {
        return Input::Memory(
            ask,
            Err(Failure::from("a newer read was asked".to_string())),
        );
    }
    let target = &ask.target;
    let result = crate::sources::newrelic::read_usage(
        newrelic,
        ask.resource,
        target.account_id,
        &target.cluster,
        &target.namespace,
        &target.deployment,
    );
    Input::Memory(ask, result)
}

pub fn read_usage(newrelic: &impl Newrelic, ask: UsageAsk, latest: &Mutex<Option<u64>>) -> Input {
    if !latest
        .lock()
        .is_ok_and(|newest| *newest == Some(ask.serial))
    {
        return Input::Usage(
            ask,
            Err(Failure::from("a newer read was asked".to_string())),
        );
    }
    let target = &ask.target;
    let result = crate::sources::newrelic::read_pod_usage(
        newrelic,
        target.account_id,
        &target.cluster,
        &target.namespace,
        &target.deployment,
    );
    Input::Usage(ask, result)
}

pub fn read_hot(newrelic: &impl Newrelic, ask: HotAsk) -> Input {
    let target = &ask.target;
    let result = crate::sources::newrelic::read_replicasets(
        newrelic,
        target.account_id,
        &target.cluster,
        &target.namespace,
        &target.deployment,
    );
    Input::Hot(ask, result)
}

impl Task for HotAsk {
    const WORKER: &'static str = "hot";

    fn crashed(self, failure: Failure) -> Input {
        Input::Hot(self, Err(failure))
    }
}

impl Task for UsageAsk {
    const WORKER: &'static str = "usage";

    fn crashed(self, failure: Failure) -> Input {
        Input::Usage(self, Err(failure))
    }
}

impl Task for crate::app::MemoryAsk {
    const WORKER: &'static str = "memory";

    fn crashed(self, failure: Failure) -> Input {
        Input::Memory(self, Err(failure))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrStateAsk {
    pub repo: String,
    pub number: u64,
}

impl Task for PrStateAsk {
    const WORKER: &'static str = "state";

    fn crashed(self, failure: Failure) -> Input {
        Input::PrState {
            repo: self.repo,
            number: self.number,
            result: Err(failure),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthAsk {
    pub key: HealthKey,
    pub fresh: bool,
}

impl Task for HealthAsk {
    const WORKER: &'static str = "health";

    fn crashed(self, failure: Failure) -> Input {
        Input::Health(self.key, News::Read(Err(failure)))
    }
}

pub fn spawn<T, F>(tx: Sender<io::Result<Input>>, mut work: F) -> Sender<T>
where
    T: Task,
    F: FnMut(T) -> Input + Send + 'static,
{
    spawn_reporting(tx, move |request, _| work(request))
}

pub fn spawn_reporting<T, F>(tx: Sender<io::Result<Input>>, mut work: F) -> Sender<T>
where
    T: Task,
    F: FnMut(T, &dyn Fn(Input)) -> Input + Send + 'static,
{
    let (requests_tx, requests) = mpsc::channel::<T>();
    thread::Builder::new()
        .name(format!("{} worker", T::WORKER))
        .spawn(move || {
            while let Ok(request) = requests.recv() {
                let report = |input: Input| {
                    let _ = tx.send(Ok(input));
                };
                let input = crash::catch(|| work(request.clone(), &report))
                    .unwrap_or_else(|failure| request.crashed(failure));
                if tx.send(Ok(input)).is_err() {
                    return;
                }
            }
        })
        .expect("the worker thread starts");
    requests_tx
}

pub struct Pacing<'a> {
    pub latest: &'a Mutex<Option<HealthKey>>,
    pub rate_limit: &'a Mutex<RateLimit>,
    pub now: &'a (dyn Fn() -> SystemTime + Sync),
    pub wait: &'a (dyn Fn(Duration) + Sync),
    pub cache: Option<&'a HealthCache>,
    pub asked: &'a HealthAsked,
    pub write: &'a (dyn Fn(Writing) + Sync),
}

#[derive(Debug)]
pub struct Writing {
    key: HealthKey,
    asked: u64,
    keep: Keep,
}

pub fn reread_health(
    gh: &(impl Github + Sync),
    key: HealthKey,
    offset_secs: i32,
    pacing: &Pacing,
    report: &dyn Fn(Input),
) -> Input {
    if let Some(cache) = pacing.cache {
        cache.forget(&key.repo, key.since, key.period.end(key.since, offset_secs));
    }
    read_health(gh, key, offset_secs, pacing, report)
}

pub fn read_health(
    gh: &(impl Github + Sync),
    key: HealthKey,
    offset_secs: i32,
    pacing: &Pacing,
    report: &dyn Fn(Input),
) -> Input {
    let asked = pacing.asked.count(&key);
    let still_latest = || {
        pacing
            .latest
            .lock()
            .is_ok_and(|newest| newest.as_ref() == Some(&key))
    };
    let pace = Pace {
        still_latest: &still_latest,
        wait: pacing.wait,
        now: pacing.now,
        rate_limit: pacing.rate_limit,
    };
    let result = read_cached(
        gh,
        pacing.cache,
        &Search {
            repo: &key.repo,
            since: key.since,
            until: key.until(offset_secs),
            now: (pacing.now)(),
        },
        &pace,
        &mut |step| report(Input::Health(key.clone(), News::Progress(step))),
    );
    match result {
        Ok(Some(Cached { pulls, keep })) => {
            if let Some(keep) = keep {
                (pacing.write)(Writing {
                    key: key.clone(),
                    asked,
                    keep,
                });
            }
            Input::Health(key, News::Read(Ok(pulls)))
        }
        Ok(None) => Input::Health(key, News::Abandoned),
        Err(failure) => Input::Health(key, News::Read(Err(failure))),
    }
}

pub fn write_health(gh: &(impl Github + Sync), writing: Writing, pacing: &Pacing) {
    let Writing { key, asked, keep } = writing;
    let still_going = || {
        pacing.latest.lock().is_ok_and(|latest| latest.is_some())
            && pacing.asked.count(&key) == asked
    };
    keep.write(
        gh,
        &Pace {
            still_latest: &still_going,
            wait: pacing.wait,
            now: pacing.now,
            rate_limit: pacing.rate_limit,
        },
    );
}
