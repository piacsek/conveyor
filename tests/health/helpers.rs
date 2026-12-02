use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::app::{HealthKey, Input, News, Request};
use conveyor::model::health::{Period, Pull, parse_page};
use ratatui::crossterm::event::KeyCode;

use crate::support::{Harness, NOW, entry, key, queue};

pub const DAY: u64 = 86_400;

pub fn midnight() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW - NOW % DAY)
}

pub fn monday() -> SystemTime {
    midnight() - Duration::from_secs(4 * DAY)
}

pub fn today() -> HealthKey {
    HealthKey {
        repo: "acme/webapp".to_string(),
        period: Period::Today,
        since: midnight(),
    }
}

pub fn this_week() -> HealthKey {
    HealthKey {
        period: Period::Week,
        since: monday(),
        ..today()
    }
}

pub fn pulls() -> Vec<Pull> {
    let value: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/health.json")).unwrap();
    parse_page(&value).unwrap().pulls
}

pub fn read(key: HealthKey) -> std::io::Result<Input> {
    Ok(Input::Health(key, News::Read(Ok(pulls()))))
}

pub fn progress(key: HealthKey, done: usize, total: usize) -> std::io::Result<Input> {
    Ok(Input::Health(key, News::Progress(done, total)))
}

pub fn failed(key: HealthKey, message: &str) -> std::io::Result<Input> {
    Ok(Input::Health(
        key,
        News::Read(Err(message.to_string().into())),
    ))
}

pub fn opened() -> Harness {
    let mut h = Harness::with_size(120, 34);
    h.run(vec![
        queue(vec![entry(1, 12, "alice", "Retry webhooks")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('H')),
    ])
    .unwrap();
    h
}

pub fn read_today() -> Harness {
    let mut h = opened();
    h.run(vec![read(today())]).unwrap();
    h.requests.clear();
    h
}

pub fn asked(key: HealthKey) -> Request {
    Request::Health(key)
}
