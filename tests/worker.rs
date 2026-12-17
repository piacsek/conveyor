use std::cell::{Cell, RefCell};
use std::io;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use conveyor::app::{
    CheckoutTarget, HotAsk, Input, MemoryAsk, MemoryTarget, MergeTarget, StatusTarget,
    UpdateTarget, UsageAsk,
};
use conveyor::config::UpdateMethod;
use conveyor::model::memory::Resource;
use conveyor::model::prs::{BranchUpdate, PrState, PullRequest, StatusChange};
use conveyor::sources::failure::{Failure, FailureKind};
use conveyor::sources::newrelic::Newrelic;
use conveyor::worker;

mod support;

use ratatui::crossterm::event::KeyCode;
use support::{
    Harness, checkout_target, compare_ask, key, merge_target, pr, prs, status_target, update_target,
};

#[test]
fn a_request_comes_back_as_the_input_the_work_built() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: MergeTarget| {
        let number = target.number;
        Input::Merged(target, Err(format!("asked for {number}").into()))
    });

    requests.send(merge_target(7, "Add a cache")).unwrap();

    let input = inputs.recv_timeout(WAIT).unwrap().unwrap();
    assert!(
        matches!(input, Input::Merged(ref target, Err(ref reason)) if target.number == 7 && reason.to_string() == "asked for 7")
    );
}

#[test]
fn two_requests_come_back_as_two_inputs_in_order() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: MergeTarget| {
        Input::Merged(target, Ok(()))
    });

    requests.send(merge_target(1, "Add a cache")).unwrap();
    requests.send(merge_target(2, "Drop a route")).unwrap();

    let first = inputs.recv_timeout(WAIT).unwrap().unwrap();
    let second = inputs.recv_timeout(WAIT).unwrap().unwrap();
    assert_eq!(first, Input::Merged(merge_target(1, "Add a cache"), Ok(())));
    assert_eq!(
        second,
        Input::Merged(merge_target(2, "Drop a route"), Ok(()))
    );
}

#[test]
fn the_worker_ends_once_nobody_reads_its_inputs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let (ended_tx, ended) = mpsc::channel();
    let guard = EndGuard(ended_tx);
    let requests = worker::spawn(inputs_tx, move |target: MergeTarget| {
        let _ = &guard;
        Input::Merged(target, Ok(()))
    });
    drop(inputs);

    requests.send(merge_target(7, "Add a cache")).unwrap();

    assert!(ended.recv_timeout(WAIT).is_ok());
}

#[test]
fn the_worker_ends_once_nobody_sends_it_requests() {
    let (inputs_tx, _inputs) = mpsc::channel();
    let (ended_tx, ended) = mpsc::channel();
    let guard = EndGuard(ended_tx);
    let requests = worker::spawn(inputs_tx, move |target: MergeTarget| {
        let _ = &guard;
        Input::Merged(target, Ok(()))
    });

    drop(requests);

    assert!(ended.recv_timeout(WAIT).is_ok());
}

#[test]
fn a_crashed_jobs_fetch_fails_that_run_and_the_next_run_gets_its_jobs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |(_, run_id): (String, u64)| {
        if run_id == 1 {
            panic!("boom");
        }
        Input::Jobs(run_id, Ok(Vec::new()))
    });

    requests.send(("acme/webapp".to_string(), 1)).unwrap();
    requests.send(("acme/webapp".to_string(), 2)).unwrap();

    let Input::Jobs(run_id, Err(failure)) = next(&inputs) else {
        panic!("the crash did not come back as a failed jobs fetch");
    };
    assert_eq!(run_id, 1);
    assert_eq!(failure.to_string(), "crashed: boom");
    assert_eq!(failure.kind(), FailureKind::Crashed);
    assert_eq!(next(&inputs), Input::Jobs(2, Ok(Vec::new())));
}

#[test]
fn a_crashed_state_read_fails_that_pull_request_and_the_next_read_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |worker::PrStateAsk { repo, number }| {
        if number == 1 {
            panic!("boom");
        }
        Input::PrState {
            repo,
            number,
            result: Ok(PrState::Open),
        }
    });

    requests.send(ask(1)).unwrap();
    requests.send(ask(2)).unwrap();

    assert_eq!(
        next(&inputs),
        Input::PrState {
            repo: "acme/webapp".to_string(),
            number: 1,
            result: Err(crashed("boom")),
        }
    );
    assert_eq!(
        next(&inputs),
        Input::PrState {
            repo: "acme/webapp".to_string(),
            number: 2,
            result: Ok(PrState::Open),
        }
    );
}

#[test]
fn a_crashed_compare_fails_that_environment_and_the_next_compare_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |ask: conveyor::app::CompareAsk| {
        if ask.base == compare_ask(7, 30).base {
            panic!("boom");
        }
        Input::Compared(ask, Ok(conveyor::model::deployed::Comparison::OffBranch))
    });

    requests.send(compare_ask(7, 30)).unwrap();
    requests.send(compare_ask(8, 30)).unwrap();

    assert_eq!(
        next(&inputs),
        Input::Compared(compare_ask(7, 30), Err(crashed("boom")))
    );
    assert_eq!(
        next(&inputs),
        Input::Compared(
            compare_ask(8, 30),
            Ok(conveyor::model::deployed::Comparison::OffBranch)
        )
    );
}

#[test]
fn a_crashed_log_fetch_fails_that_job_and_the_next_log_loads() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |(_, _, job_id): (String, u64, u64)| {
        if job_id == 10 {
            panic!("boom");
        }
        Input::Log(job_id, Ok(vec!["ok".to_string()]))
    });

    requests.send(("acme/webapp".to_string(), 1, 10)).unwrap();
    requests.send(("acme/webapp".to_string(), 1, 11)).unwrap();

    assert_eq!(next(&inputs), Input::Log(10, Err(crashed("boom"))));
    assert_eq!(next(&inputs), Input::Log(11, Ok(vec!["ok".to_string()])));
}

#[test]
fn a_crashed_rerun_fails_every_run_it_asked_for_and_the_next_rerun_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |(_, run_ids): (String, Vec<u64>)| {
        if run_ids.contains(&1) {
            panic!("boom");
        }
        Input::Rerun(run_ids.into_iter().map(|run_id| (run_id, Ok(()))).collect())
    });

    requests
        .send(("acme/webapp".to_string(), vec![1, 2]))
        .unwrap();
    requests.send(("acme/webapp".to_string(), vec![3])).unwrap();

    assert_eq!(
        next(&inputs),
        Input::Rerun(vec![(1, Err(crashed("boom"))), (2, Err(crashed("boom")))])
    );
    assert_eq!(next(&inputs), Input::Rerun(vec![(3, Ok(()))]));
}

#[test]
fn a_crashed_merge_fails_that_pull_request_and_the_next_merge_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: MergeTarget| {
        if target.number == 1 {
            panic!("boom");
        }
        Input::Merged(target, Ok(()))
    });

    requests.send(merge_target(1, "Add a cache")).unwrap();
    requests.send(merge_target(2, "Drop a route")).unwrap();

    assert_eq!(
        next(&inputs),
        Input::Merged(merge_target(1, "Add a cache"), Err(crashed("boom")))
    );
    assert_eq!(
        next(&inputs),
        Input::Merged(merge_target(2, "Drop a route"), Ok(()))
    );
}

#[test]
fn a_crashed_update_fails_that_pull_request_and_the_next_update_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: UpdateTarget| {
        if target.number == 1 {
            panic!("boom");
        }
        Input::BranchUpdated(target, Ok(BranchUpdate::Updated))
    });

    requests
        .send(update_target(1, "Add a cache", UpdateMethod::Merge))
        .unwrap();
    requests
        .send(update_target(2, "Drop a route", UpdateMethod::Merge))
        .unwrap();

    assert_eq!(
        next(&inputs),
        Input::BranchUpdated(
            update_target(1, "Add a cache", UpdateMethod::Merge),
            Err(crashed("boom"))
        )
    );
    assert_eq!(
        next(&inputs),
        Input::BranchUpdated(
            update_target(2, "Drop a route", UpdateMethod::Merge),
            Ok(BranchUpdate::Updated)
        )
    );
}

#[test]
fn a_crashed_status_change_fails_that_pull_request_and_the_next_change_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: StatusTarget| {
        if target.number == 1 {
            panic!("boom");
        }
        Input::StatusChanged(target, Ok(()))
    });

    requests
        .send(status_target(1, "Add a cache", StatusChange::Ready))
        .unwrap();
    requests
        .send(status_target(2, "Drop a route", StatusChange::Draft))
        .unwrap();

    assert_eq!(
        next(&inputs),
        Input::StatusChanged(
            status_target(1, "Add a cache", StatusChange::Ready),
            Err(crashed("boom"))
        )
    );
    assert_eq!(
        next(&inputs),
        Input::StatusChanged(
            status_target(2, "Drop a route", StatusChange::Draft),
            Ok(())
        )
    );
}

#[test]
fn a_crashed_checkout_fails_that_pull_request_and_the_next_checkout_runs() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |target: CheckoutTarget| {
        if target.number == 1 {
            panic!("boom");
        }
        Input::CheckedOut(target, Ok(()))
    });

    requests.send(checkout_target(1, None)).unwrap();
    requests.send(checkout_target(2, None)).unwrap();

    assert_eq!(
        next(&inputs),
        Input::CheckedOut(checkout_target(1, None), Err(crashed("boom")))
    );
    assert_eq!(
        next(&inputs),
        Input::CheckedOut(checkout_target(2, None), Ok(()))
    );
}

#[test]
fn a_panic_that_carries_no_text_still_fails_its_request() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |_: MergeTarget| -> Input {
        std::panic::panic_any(7_u8);
    });

    requests.send(merge_target(1, "Add a cache")).unwrap();

    assert_eq!(
        next(&inputs),
        Input::Merged(
            merge_target(1, "Add a cache"),
            Err(crashed("a panic with no message"))
        )
    );
}

#[test]
fn a_crashed_merge_marks_its_card_with_the_crash() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn(inputs_tx, |_: MergeTarget| -> Input {
        panic!("boom");
    });
    let mut h = Harness::new();
    h.run(vec![
        prs(vec![mergeable(1, "Add a cache")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('m')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    requests.send(merge_target(1, "Add a cache")).unwrap();
    h.run(vec![Ok(next(&inputs))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("! merge failed: crashed: boom"), "{screen}");
}

#[test]
fn a_memory_ask_no_longer_the_latest_runs_nothing() {
    let newrelic = Counted::default();
    let latest = Mutex::new(Some(2));

    let input = worker::read_memory(&newrelic, memory_ask(1), &latest);

    assert_eq!(newrelic.calls.get(), 0);
    assert!(matches!(input, Input::Memory(ref ask, Err(_)) if ask.serial == 1));
}

#[test]
fn the_latest_memory_ask_reads_new_relic() {
    let newrelic = Counted::default();
    let latest = Mutex::new(Some(2));

    let input = worker::read_memory(&newrelic, memory_ask(2), &latest);

    assert_eq!(newrelic.calls.get(), 1);
    assert!(matches!(input, Input::Memory(ref ask, Ok(_)) if ask.serial == 2));
}

#[test]
fn a_cpu_ask_reads_the_cpu_utilization() {
    let newrelic = Counted::default();
    let latest = Mutex::new(Some(2));
    let mut ask = memory_ask(2);
    ask.resource = Resource::Cpu;

    worker::read_memory(&newrelic, ask, &latest);

    let queries = newrelic.queries.borrow();
    assert!(
        queries[0].starts_with("SELECT max(cpuCoresUtilization) FROM K8sContainerSample "),
        "{queries:?}"
    );
}

#[test]
fn a_usage_ask_no_longer_the_latest_reads_nothing() {
    let newrelic = Counted::default();
    let latest = Mutex::new(Some(2));

    let input = worker::read_usage(&newrelic, usage_ask(1), &latest);

    assert_eq!(newrelic.calls.get(), 0);
    assert!(matches!(input, Input::Usage(ref ask, Err(_)) if ask.serial == 1));
}

#[test]
fn the_latest_usage_ask_reads_each_pod_once() {
    let newrelic = Counted::default();
    let latest = Mutex::new(Some(2));

    let input = worker::read_usage(&newrelic, usage_ask(2), &latest);

    assert!(matches!(input, Input::Usage(ref ask, Ok(_)) if ask.serial == 2));
    let queries = newrelic.queries.borrow();
    assert_eq!(queries.len(), 1);
    assert!(
        queries[0].starts_with("SELECT latest(cpuCoresUtilization), latest(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' "),
        "{queries:?}"
    );
}

#[test]
fn a_hot_ask_reads_each_replicaset_of_the_environment_once() {
    let newrelic = Counted::default();
    let ask = HotAsk {
        tab: 1,
        target: memory_ask(1).target,
    };

    let input = worker::read_hot(&newrelic, ask.clone());

    assert_eq!(input, Input::Hot(ask, Ok(Vec::new())));
    let queries = newrelic.queries.borrow();
    assert_eq!(queries.len(), 1);
    assert!(
        queries[0].starts_with("SELECT average(cpuCoresUtilization), average(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' "),
        "{queries:?}"
    );
}

const WAIT: Duration = Duration::from_secs(5);

fn next(inputs: &mpsc::Receiver<io::Result<Input>>) -> Input {
    inputs.recv_timeout(WAIT).unwrap().unwrap()
}

fn crashed(message: &str) -> Failure {
    Failure::crashed(&message.to_string())
}

fn mergeable(number: u64, title: &str) -> PullRequest {
    let mut pull = pr(number, title);
    pull.head_oid = format!("8c1f2a7d{number}");
    pull
}

struct EndGuard(mpsc::Sender<()>);

impl Drop for EndGuard {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

fn ask(number: u64) -> worker::PrStateAsk {
    worker::PrStateAsk {
        repo: "acme/webapp".to_string(),
        number,
    }
}

#[derive(Default)]
struct Counted {
    calls: Cell<u32>,
    queries: RefCell<Vec<String>>,
}

impl Newrelic for Counted {
    fn nrql(&self, _account_id: u64, query: &str) -> Result<String, Failure> {
        self.calls.set(self.calls.get() + 1);
        self.queries.borrow_mut().push(query.to_string());
        Ok(r#"{"actor": {"account": {"nrql": {"results": []}}}}"#.to_string())
    }
}

fn memory_ask(serial: u64) -> MemoryAsk {
    MemoryAsk {
        target: MemoryTarget {
            env: "prod".to_string(),
            system: "api".to_string(),
            target: "ctx / web / api".to_string(),
            account_id: 7,
            cluster: "acme-prod".to_string(),
            namespace: "web".to_string(),
            deployment: "api".to_string(),
        },
        resource: Resource::Memory,
        serial,
    }
}

fn usage_ask(serial: u64) -> UsageAsk {
    UsageAsk {
        target: memory_ask(serial).target,
        serial,
    }
}
