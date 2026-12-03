use std::sync::mpsc;
use std::time::Duration;

use conveyor::app::{Input, News};
use conveyor::worker;

use conveyor::sources::health::Progress;

use crate::helpers::today;

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn a_reporting_worker_sends_its_progress_before_its_answer() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn_reporting(inputs_tx, |ask: worker::HealthAsk, report| {
        report(Input::Health(
            ask.key.clone(),
            News::Progress(progress(1, 2)),
        ));
        Input::Health(ask.key, News::Read(Ok(Vec::new())))
    });

    requests.send(ask()).unwrap();

    let first = inputs.recv_timeout(WAIT).unwrap().unwrap();
    let second = inputs.recv_timeout(WAIT).unwrap().unwrap();
    assert_eq!(
        first,
        Input::Health(today(), News::Progress(progress(1, 2)))
    );
    assert_eq!(second, Input::Health(today(), News::Read(Ok(Vec::new()))));
}

#[test]
fn a_reading_that_panics_answers_with_the_crash() {
    let (inputs_tx, inputs) = mpsc::channel();
    let requests = worker::spawn_reporting(inputs_tx, |_: worker::HealthAsk, _| -> Input {
        panic!("boom")
    });

    requests.send(ask()).unwrap();

    let input = inputs.recv_timeout(WAIT).unwrap().unwrap();
    let Input::Health(key, News::Read(Err(failure))) = input else {
        panic!("not a failed reading: {input:?}");
    };
    assert_eq!(key, today());
    assert_eq!(failure.to_string(), "crashed: boom");
}

fn progress(done: usize, total: usize) -> Progress {
    Progress {
        done,
        total,
        waiting: false,
    }
}

fn ask() -> worker::HealthAsk {
    worker::HealthAsk {
        key: today(),
        fresh: false,
    }
}
