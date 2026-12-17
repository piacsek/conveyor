use std::io;

use conveyor::app::{Input, MemoryAsk, MemoryTarget, Request};
use conveyor::config::{Config, Icons, Newrelic};
use conveyor::model::memory::{PodMemory, Resource, Sample};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Modifier;

use crate::support::{Harness, NOW, deployed_in, deployment, key, tick_at};

#[test]
fn the_title_names_the_application_and_the_environment() {
    let mut h = watched();

    h.run(open_prod(vec![])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("┌ acme · prod ─"), "{screen}");
    assert!(!screen.contains("memory · prod"), "{screen}");
}

#[test]
fn without_a_system_the_title_names_the_environment_alone() {
    let mut h = watched();

    h.run(open_in("", vec![])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("┌ prod ─"), "{screen}");
}

#[test]
fn the_popup_opens_on_memory_with_the_resources_on_its_first_line() {
    let mut h = watched();

    h.run(open_prod(vec![])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ Memory  CPU "), "{screen}");
    assert!(
        screen.contains("reading memory from New Relic…"),
        "{screen}"
    );
    assert!(modifier_of(&h, "Memory").contains(Modifier::REVERSED));
    assert!(modifier_of(&h, "Memory").contains(Modifier::BOLD));
    assert!(modifier_of(&h, "CPU").contains(Modifier::DIM));
    assert!(!modifier_of(&h, "CPU").contains(Modifier::REVERSED));
    assert_eq!(chart_requests(&h), vec![ask(Resource::Memory, 1)]);
}

#[test]
fn under_nerd_icons_each_resource_name_follows_its_icon() {
    let mut h = watched();
    h.app.config.ui.icons = Icons::Nerd;

    h.run(open_prod(vec![])).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("│ \u{f035b} Memory  \u{f0e7} CPU "),
        "{screen}"
    );
    assert!(modifier_of(&h, "\u{f035b} Memory").contains(Modifier::REVERSED));
    assert!(modifier_of(&h, "\u{f0e7} CPU").contains(Modifier::DIM));
}

#[test]
fn the_hint_lists_h_and_l() {
    let mut h = watched();

    h.run(open_prod(vec![])).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("h/l resource · d pods · r re-read · Esc close"),
        "{screen}"
    );
}

#[test]
fn l_shows_cpu_and_reads_it() {
    let mut h = watched();

    h.run(open_prod(vec![key(KeyCode::Char('l'))])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("reading CPU from New Relic…"), "{screen}");
    assert!(modifier_of(&h, "CPU").contains(Modifier::REVERSED));
    assert!(!modifier_of(&h, "Memory").contains(Modifier::REVERSED));
    assert_eq!(
        chart_requests(&h),
        vec![ask(Resource::Memory, 1), ask(Resource::Cpu, 2)]
    );
}

#[test]
fn l_on_the_last_resource_does_not_wrap() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
    ]))
    .unwrap();

    assert!(modifier_of(&h, "CPU").contains(Modifier::REVERSED));
    assert_eq!(
        chart_requests(&h),
        vec![ask(Resource::Memory, 1), ask(Resource::Cpu, 2)]
    );
}

#[test]
fn h_on_the_first_resource_does_not_wrap() {
    let mut h = watched();

    h.run(open_prod(vec![key(KeyCode::Char('h'))])).unwrap();

    assert!(modifier_of(&h, "Memory").contains(Modifier::REVERSED));
    assert_eq!(chart_requests(&h), vec![ask(Resource::Memory, 1)]);
}

#[test]
fn h_goes_back_to_memory_and_reads_it_again() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('h')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("reading memory from New Relic…"),
        "{screen}"
    );
    assert_eq!(
        chart_requests(&h),
        vec![
            ask(Resource::Memory, 1),
            ask(Resource::Cpu, 2),
            ask(Resource::Memory, 3)
        ]
    );
}

#[test]
fn switching_drops_the_chart_on_screen() {
    let mut h = watched();

    h.run(open_prod(vec![
        answered(Resource::Memory, 1, vec![pod("api-7c9d8b6f5-x2k4q", 4000)]),
        key(KeyCode::Char('l')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("reading CPU from New Relic…"), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-x2k4q"), "{screen}");
}

#[test]
fn a_memory_answer_landing_after_the_switch_to_cpu_is_dropped() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        answered(Resource::Memory, 1, vec![pod("api-7c9d8b6f5-x2k4q", 4000)]),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("reading CPU from New Relic…"), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-x2k4q"), "{screen}");
}

#[test]
fn r_and_the_timer_read_the_resource_shown() {
    let mut h = watched();

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        answered(Resource::Cpu, 2, Vec::new()),
        key(KeyCode::Char('r')),
        answered(Resource::Cpu, 3, Vec::new()),
        tick_at(NOW + 30),
    ]))
    .unwrap();

    assert_eq!(
        chart_requests(&h),
        vec![
            ask(Resource::Memory, 1),
            ask(Resource::Cpu, 2),
            ask(Resource::Cpu, 3),
            ask(Resource::Cpu, 4)
        ]
    );
}

#[test]
fn the_cpu_y_axis_scales_past_100_percent() {
    let mut h = Harness::with_config(160, 30, config());

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        answered(Resource::Cpu, 2, vec![pod("api-7c9d8b6f5-x2k4q", 20750)]),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("220%"), "{screen}");
    assert!(screen.contains("110%"), "{screen}");
}

#[test]
fn the_cpu_legend_folds_replaced_pods_too() {
    let mut h = Harness::with_config(160, 30, config());
    let mut old = pod("api-5b8c7d9e4-a1b2c", 3000);
    old.samples.truncate(20);

    h.run(open_prod(vec![
        key(KeyCode::Char('l')),
        answered(
            Resource::Cpu,
            2,
            vec![old, pod("api-7c9d8b6f5-x2k4q", 2000)],
        ),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ 1 replaced"),
        "{screen}"
    );
}

fn config() -> Config {
    Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        ..Config::default()
    }
}

fn watched() -> Harness {
    Harness::with_config(160, 24, config())
}

fn open_prod(then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    open_in("acme", then)
}

fn open_in(system: &str, then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut row = deployment("prod", 2, None);
    row.namespace = "web".to_string();
    row.deployment = "api".to_string();
    row.target = "ctx / web / api".to_string();
    row.newrelic_cluster = Some("acme-prod".to_string());
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed_in(0, system, vec![row]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
    ];
    inputs.extend(then);
    inputs
}

fn ask(resource: Resource, serial: u64) -> MemoryAsk {
    MemoryAsk {
        target: MemoryTarget {
            env: "prod".to_string(),
            system: "acme".to_string(),
            target: "ctx / web / api".to_string(),
            account_id: 1234567,
            cluster: "acme-prod".to_string(),
            namespace: "web".to_string(),
            deployment: "api".to_string(),
        },
        resource,
        serial,
    }
}

fn answered(resource: Resource, serial: u64, pods: Vec<PodMemory>) -> io::Result<Input> {
    Ok(Input::Memory(ask(resource, serial), Ok(pods)))
}

fn pod(name: &str, base: u32) -> PodMemory {
    PodMemory {
        pod: name.to_string(),
        samples: (0..60)
            .map(|minute| Sample {
                at: i64::try_from(NOW).unwrap() - 3600 + 60 * minute,
                hundredths: base + u32::try_from(minute).unwrap() * 10,
            })
            .collect(),
    }
}

fn chart_requests(h: &Harness) -> Vec<MemoryAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Memory(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

fn modifier_of(h: &Harness, word: &str) -> Modifier {
    let screen = h.screen();
    let (y, x) = screen
        .lines()
        .enumerate()
        .find_map(|(y, line)| {
            line.find(&format!(" {word} "))
                .map(|at| (y, line[..at].chars().count() + 1))
        })
        .unwrap_or_else(|| panic!("{word} not on screen: {screen}"));
    h.cell(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
        .modifier
}
