use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::app::{HealthKey, Input, News, Request};
use conveyor::model::health::{Period, Pull, parse_page};
use conveyor::sources::health::Progress;
use ratatui::crossterm::event::KeyCode;

use crate::support::{Harness, NOW, entry, health_key, key, queue};

pub const DAY: u64 = 86_400;
pub const JAN_1_2027: u64 = 1_798_761_600;

pub fn midnight() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW - NOW % DAY)
}

pub fn monday() -> SystemTime {
    midnight() - Duration::from_secs(4 * DAY)
}

pub fn today() -> HealthKey {
    health_key(Period::Today, midnight())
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
    Ok(Input::Health(
        key,
        News::Progress(Progress {
            done,
            total,
            waiting: false,
        }),
    ))
}

pub fn waiting(key: HealthKey, done: usize, total: usize) -> std::io::Result<Input> {
    Ok(Input::Health(
        key,
        News::Progress(Progress {
            done,
            total,
            waiting: true,
        }),
    ))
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

pub fn rights(count: usize) -> Vec<std::io::Result<conveyor::app::Input>> {
    (0..count).map(|_| key(KeyCode::Right)).collect()
}

pub fn last_three_months() -> HealthKey {
    health_key(
        Period::ThreeMonths,
        midnight() - Duration::from_secs(92 * DAY),
    )
}

pub fn this_year() -> HealthKey {
    health_key(Period::Year, UNIX_EPOCH + Duration::from_secs(JAN_1_2027))
}

pub fn last_year() -> HealthKey {
    health_key(
        Period::LastYear,
        UNIX_EPOCH + Duration::from_secs(JAN_1_2027 - 365 * DAY),
    )
}

pub fn count(screen: &str, label: &str) -> Option<u64> {
    screen.lines().find_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        words.windows(3).find_map(|window| {
            (["│", "├", "└"].contains(&window[0]) && window[1] == label)
                .then(|| window[2].parse().ok())
                .flatten()
        })
    })
}
