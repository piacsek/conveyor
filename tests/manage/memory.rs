use std::io;

use conveyor::app::{Input, MemoryAsk, MemoryTarget, Request};
use conveyor::config::{Config, Newrelic};
use conveyor::model::deployed::Deployment;
use conveyor::model::memory::{PodMemory, Resource, Sample};
use ratatui::crossterm::event::KeyCode;

use crate::support::{Harness, NOW, deployed, deployment, key, tick_at};

#[test]
fn g_is_offered_on_an_environment_with_a_newrelic_cluster() {
    let mut h = watched();

    h.run(on_prod(vec![key(KeyCode::Char('S'))])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("g  memory"), "{screen}");
    assert!(!screen.contains("g  memory ·"), "{screen}");
}

#[test]
fn without_an_account_id_g_is_dim_and_reads_nothing() {
    let mut h = Harness::with_size(160, 24);

    h.run(on_prod(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("g  memory · no [newrelic] account_id"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_memory), "{:?}", h.requests);
}

#[test]
fn without_a_newrelic_cluster_g_is_dim_and_reads_nothing() {
    let mut h = watched();
    let mut row = prod();
    row.newrelic_cluster = None;

    h.run(on(
        row,
        vec![key(KeyCode::Char('S')), key(KeyCode::Char('g'))],
    ))
    .unwrap();

    assert!(
        h.screen()
            .contains("g  memory · no newrelic_cluster for prod"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_memory), "{:?}", h.requests);
}

#[test]
fn without_a_namespace_g_is_dim_and_reads_nothing() {
    let mut h = watched();
    let mut row = prod();
    row.namespace = String::new();

    h.run(on(
        row,
        vec![key(KeyCode::Char('S')), key(KeyCode::Char('g'))],
    ))
    .unwrap();

    assert!(
        h.screen().contains("g  memory · no namespace for prod"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_memory), "{:?}", h.requests);
}

#[test]
fn g_opens_the_popup_and_reads_the_environment() {
    let mut h = watched();

    h.run(open_prod(vec![])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("api · prod"), "{screen}");
    assert!(
        screen.contains("reading memory from New Relic…"),
        "{screen}"
    );
    assert!(screen.contains("r re-read · Esc close"), "{screen}");
    assert_eq!(memory_requests(&h), vec![ask(1)]);
}

#[test]
fn an_empty_answer_says_there_are_no_samples() {
    let mut h = watched();

    h.run(open_prod(vec![answered(1, Ok(Vec::new()))])).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("no samples in the last hour for container api in web"),
        "{screen}"
    );
    assert!(!screen.contains("reading memory"), "{screen}");
}

#[test]
fn at_the_narrowest_width_the_empty_line_wraps_whole() {
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        ..Config::default()
    };
    let mut h = Harness::with_config(28, 24, config);

    h.run(open_prod(vec![answered(1, Ok(Vec::new()))])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ no samples in the last   │"), "{screen}");
    assert!(screen.contains("│ hour for container api   │"), "{screen}");
    assert!(screen.contains("│ in web                   │"), "{screen}");
}

#[test]
fn a_failed_read_shows_its_message_in_the_popup() {
    let mut h = watched();

    h.run(open_prod(vec![answered(
        1,
        Err("newrelic not found on PATH"),
    )]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("api · prod"), "{screen}");
    assert!(screen.contains("newrelic not found on PATH"), "{screen}");
}

#[test]
fn an_ask_is_the_latest_until_the_popup_closes() {
    let mut h = watched();

    h.run(open_prod(Vec::new())).unwrap();
    let asked = *h.app.memory_latest.lock().unwrap();
    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert_eq!(asked, Some(1));
    assert_eq!(*h.app.memory_latest.lock().unwrap(), None);
}

#[test]
fn a_result_after_esc_is_dropped() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Esc),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
        answered(1, Ok(Vec::new())),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("reading memory from New Relic…"),
        "{screen}"
    );
    assert!(!screen.contains("no samples"), "{screen}");
    assert_eq!(memory_requests(&h), vec![ask(1), ask(2)]);
}

#[test]
fn q_closes_the_popup_without_quitting() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('q')),
        key(KeyCode::Char('j')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(!screen.contains("api · prod"), "{screen}");
}

#[test]
fn r_reads_again_once_the_last_read_answered() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('r')),
        answered(1, Ok(Vec::new())),
        key(KeyCode::Char('r')),
    ]))
    .unwrap();

    assert_eq!(memory_requests(&h), vec![ask(1), ask(2)]);
}

#[test]
fn the_popup_reads_again_every_30_seconds_while_open() {
    let mut h = watched();

    h.run(open_prod(vec![
        answered(1, Ok(Vec::new())),
        tick_at(NOW + 29),
        tick_at(NOW + 30),
        tick_at(NOW + 31),
    ]))
    .unwrap();

    assert_eq!(memory_requests(&h), vec![ask(1), ask(2)]);
}

#[test]
fn the_30_seconds_count_from_when_the_answer_landed() {
    let mut h = watched();

    h.run(open_prod(vec![
        tick_at(NOW + 20),
        answered(1, Ok(Vec::new())),
        tick_at(NOW + 49),
    ]))
    .unwrap();

    assert_eq!(memory_requests(&h), vec![ask(1)]);
}

#[test]
fn nothing_more_is_due_while_a_read_is_unanswered() {
    let mut h = watched();

    h.run(open_prod(vec![tick_at(NOW + 31), tick_at(NOW + 90)]))
        .unwrap();

    assert_eq!(memory_requests(&h), vec![ask(1)]);
}

#[test]
fn a_closed_popup_reads_nothing_more() {
    let mut h = watched();

    h.run(open_prod(vec![
        answered(1, Ok(Vec::new())),
        key(KeyCode::Esc),
        tick_at(NOW + 60),
    ]))
    .unwrap();

    assert_eq!(memory_requests(&h), vec![ask(1)]);
}

#[test]
fn a_re_read_keeps_the_last_answer_on_screen() {
    let mut h = watched();

    h.run(open_prod(vec![
        answered(1, Ok(vec![pod("api-7c9d8b6f5-x2k4q")])),
        key(KeyCode::Char('r')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("api-7c9d8b6f5-x2k4q"), "{screen}");
    assert!(!screen.contains("reading memory"), "{screen}");
}

fn watched() -> Harness {
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        ..Config::default()
    };
    Harness::with_config(160, 24, config)
}

fn prod() -> Deployment {
    let mut row = deployment("prod", 2, None);
    row.namespace = "web".to_string();
    row.deployment = "api".to_string();
    row.target = "ctx / web / api".to_string();
    row.newrelic_cluster = Some("acme-prod".to_string());
    row
}

fn on(row: Deployment, then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![row]),
    ];
    inputs.extend(then);
    inputs
}

fn on_prod(then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    on(prod(), then)
}

fn open_prod(then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = vec![key(KeyCode::Char('S')), key(KeyCode::Char('g'))];
    inputs.extend(then);
    on_prod(inputs)
}

fn target() -> MemoryTarget {
    MemoryTarget {
        env: "prod".to_string(),
        system: "api".to_string(),
        target: "ctx / web / api".to_string(),
        account_id: 1234567,
        cluster: "acme-prod".to_string(),
        namespace: "web".to_string(),
        deployment: "api".to_string(),
    }
}

fn ask(serial: u64) -> MemoryAsk {
    MemoryAsk {
        target: target(),
        resource: Resource::Memory,
        serial,
    }
}

fn answered(serial: u64, result: Result<Vec<PodMemory>, &str>) -> io::Result<Input> {
    Ok(Input::Memory(
        ask(serial),
        result.map_err(|err| err.to_string().into()),
    ))
}

fn pod(name: &str) -> PodMemory {
    PodMemory {
        pod: name.to_string(),
        samples: (0..60)
            .map(|minute| Sample {
                at: i64::try_from(NOW).unwrap() - 3600 + 60 * minute,
                hundredths: 4000 + u32::try_from(minute).unwrap() * 10,
            })
            .collect(),
    }
}

fn memory_requests(h: &Harness) -> Vec<MemoryAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Memory(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

fn is_memory(request: &Request) -> bool {
    matches!(request, Request::Memory(_))
}
