mod support;

use std::io;

use conveyor::app::Stage;
use conveyor::app::{Input, MemoryTarget, Request, UsageAsk};
use conveyor::config::{Config, Deploy, Icons, Newrelic, Repo};
use conveyor::model::deployed::{Deployment, LastExit, Pod};
use conveyor::model::usage::PodUsage;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::{Color, Modifier};

use support::{Harness, deployed, deployed_in, deployment, failed_in, key};

#[test]
fn the_details_pane_on_an_environment_asks_new_relic_once_for_its_pods() {
    let mut h = watched();

    h.run(details_on(prod(), Vec::new())).unwrap();

    assert_eq!(usage_requests(&h), vec![ask(1)]);
}

#[test]
fn an_answer_puts_each_pods_cpu_and_memory_on_a_line_under_its_row() {
    let mut h = watched();

    h.run(details_on(
        prod(),
        vec![answered(
            1,
            Ok(vec![
                usage("api-5b8f7c6d94-hq4zt", Some(12), Some(41)),
                usage("api-5b8f7c6d94-m7wvn", Some(78), Some(88)),
            ]),
        )],
    ))
    .unwrap();

    assert_eq!(
        row_of(&h, "api-5b8f7c6d94-hq4zt"),
        "✓ api-5b8f7c6d94-hq4zt  Running  restarts 0"
    );
    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU 12%  Mem 41%");
    assert_eq!(
        row_of(&h, "api-5b8f7c6d94-m7wvn"),
        "✓ api-5b8f7c6d94-m7wvn  Running  restarts 0"
    );
    assert_eq!(under(&h, "api-5b8f7c6d94-m7wvn"), "  CPU 78%  Mem 88%");
}

#[test]
fn before_the_answer_each_pod_row_reads_dim_dashes() {
    let mut h = watched();

    h.run(details_on(prod(), Vec::new())).unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU –  Mem –");
    assert!(cell_at(&h, "CPU –").add_modifier.contains(Modifier::DIM));
    assert!(cell_at(&h, "Mem –").add_modifier.contains(Modifier::DIM));
}

#[test]
fn a_pod_missing_from_the_answer_reads_dim_dashes() {
    let mut h = watched();

    h.run(details_on(
        prod(),
        vec![answered(
            1,
            Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), None)]),
        )],
    ))
    .unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU 12%  Mem –");
    assert_eq!(under(&h, "api-5b8f7c6d94-m7wvn"), "  CPU –  Mem –");
}

#[test]
fn a_failed_read_reads_dim_dashes_and_puts_no_error_on_the_pane() {
    let mut h = watched();

    h.run(details_on(
        prod(),
        vec![answered(1, Err("newrelic not found on PATH"))],
    ))
    .unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU –  Mem –");
    let screen = h.screen();
    assert!(!screen.contains("newrelic not found on PATH"), "{screen}");
}

#[test]
fn without_a_newrelic_cluster_the_rows_read_dashes_and_nothing_is_asked() {
    let mut h = watched();
    let mut row = prod();
    row.newrelic_cluster = None;

    h.run(details_on(row, Vec::new())).unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU –  Mem –");
    assert_eq!(usage_requests(&h), Vec::new());
}

#[test]
fn each_segment_is_coloured_by_its_band() {
    let mut h = watched();
    h.terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 36)).unwrap();
    let mut row = prod();
    row.pods = vec![
        running("api-1"),
        running("api-2"),
        running("api-3"),
        running("api-4"),
    ];

    h.run(details_on(
        row,
        vec![answered(
            1,
            Ok(vec![
                usage("api-1", Some(69), Some(70)),
                usage("api-2", Some(84), Some(85)),
                usage("api-3", Some(94), Some(95)),
                usage("api-4", Some(134), Some(12)),
            ]),
        )],
    ))
    .unwrap();

    assert_eq!(cell_at(&h, "CPU 69%").fg, Some(Color::Green));
    assert_eq!(cell_at(&h, "Mem 70%").fg, Some(Color::Yellow));
    assert_eq!(cell_at(&h, "CPU 84%").fg, Some(Color::Yellow));
    assert_eq!(cell_at(&h, "Mem 85%").fg, Some(Color::Indexed(208)));
    assert_eq!(cell_at(&h, "CPU 94%").fg, Some(Color::Indexed(208)));
    assert_eq!(cell_at(&h, "Mem 95%").fg, Some(Color::Red));
    assert_eq!(cell_at(&h, "CPU 134%").fg, Some(Color::Red));
    assert_eq!(cell_at(&h, "Mem 12%").fg, Some(Color::Green));
    assert_eq!(cell_at(&h, "134%").fg, Some(Color::Red));
}

#[test]
fn nerd_icons_lead_each_segment_in_its_colour() {
    let mut h = watched();
    h.app.config.ui.icons = Icons::Nerd;

    h.run(details_on(
        prod(),
        vec![answered(
            1,
            Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), Some(88))]),
        )],
    ))
    .unwrap();

    assert_eq!(
        under(&h, "api-5b8f7c6d94-hq4zt"),
        "  \u{f0e7} CPU 12%  \u{f035b} Mem 88%"
    );
    assert_eq!(
        under(&h, "api-5b8f7c6d94-m7wvn"),
        "  \u{f0e7} CPU –  \u{f035b} Mem –"
    );
    assert_eq!(cell_at(&h, "\u{f0e7} CPU 12%").fg, Some(Color::Green));
    assert_eq!(
        cell_at(&h, "\u{f035b} Mem 88%").fg,
        Some(Color::Indexed(208))
    );
    assert!(
        cell_at(&h, "\u{f0e7} CPU –")
            .add_modifier
            .contains(Modifier::DIM)
    );
}

#[test]
fn a_deployed_refresh_asks_again_once_and_keeps_the_last_answer_meanwhile() {
    let mut h = watched();

    h.run(details_on(
        prod(),
        vec![
            answered(
                1,
                Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), Some(41))]),
            ),
            deployed(vec![prod()]),
            deployed(vec![prod()]),
        ],
    ))
    .unwrap();

    assert_eq!(usage_requests(&h), vec![ask(1), ask(2)]);
    let screen = h.screen();
    assert!(screen.contains("CPU 12%  Mem 41%"), "{screen}");
}

#[test]
fn an_answer_for_a_row_no_longer_shown_is_dropped() {
    let mut h = watched();
    let mut staging = prod();
    staging.env = "staging".to_string();

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![prod(), staging]),
        key(KeyCode::Char('d')),
        key(KeyCode::Char('j')),
        answered(
            1,
            Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), Some(41))]),
        ),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(!screen.contains("CPU 12%"), "{screen}");
    assert_eq!(usage_requests(&h).len(), 2);
    assert_eq!(usage_requests(&h)[1].target.env, "staging");
    assert_eq!(*h.app.usage_latest.lock().unwrap(), Some(2));
}

#[test]
fn closing_the_pane_ends_the_latest_ask() {
    let mut h = watched();

    h.run(details_on(prod(), vec![key(KeyCode::Char('d'))]))
        .unwrap();

    assert_eq!(*h.app.usage_latest.lock().unwrap(), None);
    assert_eq!(usage_requests(&h), vec![ask(1)]);
}

#[test]
fn on_a_narrow_pane_the_usage_stays_whole_on_its_own_line() {
    let mut h = watched();
    h.terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 30)).unwrap();

    h.run(details_on(
        prod(),
        vec![answered(
            1,
            Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), Some(41))]),
        )],
    ))
    .unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU 12%  Mem 41%");
}

#[test]
fn the_usage_line_comes_before_the_pods_last_exit() {
    let mut h = watched();
    let mut row = prod();
    row.pods[0].last_exit = Some(LastExit {
        reason: "OOMKilled".to_string(),
        exit_code: 137,
    });

    h.run(details_on(
        row,
        vec![answered(
            1,
            Ok(vec![usage("api-5b8f7c6d94-hq4zt", Some(12), Some(41))]),
        )],
    ))
    .unwrap();

    assert_eq!(under(&h, "api-5b8f7c6d94-hq4zt"), "  CPU 12%  Mem 41%");
    assert_eq!(
        under(&h, "CPU 12%  Mem 41%"),
        "    last exit: OOMKilled (137)"
    );
}

#[test]
fn a_background_deployed_tab_landing_asks_nothing() {
    let mut h = two_tabs();

    h.run(details_on(
        prod(),
        vec![
            answered(1, Ok(Vec::new())),
            deployed_in(1, "worker", Vec::new()),
        ],
    ))
    .unwrap();

    assert_eq!(usage_requests(&h), vec![ask(1)]);
}

#[test]
fn a_failed_fetch_of_the_shown_deployed_tab_asks_nothing() {
    let mut h = two_tabs();

    h.run(details_on(
        prod(),
        vec![
            answered(1, Ok(Vec::new())),
            failed_in(Stage::Deployed, 0, "kubectl did not answer"),
        ],
    ))
    .unwrap();

    assert_eq!(usage_requests(&h), vec![ask(1)]);
}

#[test]
fn the_shown_deployed_tab_landing_asks_once_more() {
    let mut h = two_tabs();

    h.run(details_on(
        prod(),
        vec![answered(1, Ok(Vec::new())), deployed(vec![prod()])],
    ))
    .unwrap();

    assert_eq!(usage_requests(&h), vec![ask(1), ask(2)]);
}

fn two_tabs() -> Harness {
    let system = |name: &str| Deploy {
        system: name.to_string(),
        ..Deploy::default()
    };
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        repo: vec![Repo {
            name: "acme/webapp".to_string(),
            deploy: vec![system("api"), system("worker")],
            ..Repo::default()
        }],
        ..Config::default()
    };
    Harness::with_config(160, 30, config)
}

fn watched() -> Harness {
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        ..Config::default()
    };
    Harness::with_config(160, 30, config)
}

fn prod() -> Deployment {
    let mut row = deployment("prod", 2, None);
    row.namespace = "web".to_string();
    row.deployment = "api".to_string();
    row.target = "ctx / web / api".to_string();
    row.newrelic_cluster = Some("acme-prod".to_string());
    row.pods = vec![
        running("api-5b8f7c6d94-hq4zt"),
        running("api-5b8f7c6d94-m7wvn"),
    ];
    row
}

fn running(name: &str) -> Pod {
    Pod {
        name: name.to_string(),
        phase: "Running".to_string(),
        ready: true,
        ..Pod::default()
    }
}

fn details_on(row: Deployment, then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![row]),
        key(KeyCode::Char('d')),
    ];
    inputs.extend(then);
    inputs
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

fn ask(serial: u64) -> UsageAsk {
    UsageAsk {
        target: target(),
        serial,
    }
}

fn usage_requests(h: &Harness) -> Vec<UsageAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Usage(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

fn answered(serial: u64, result: Result<Vec<PodUsage>, &str>) -> io::Result<Input> {
    Ok(Input::Usage(
        ask(serial),
        result.map_err(|err| err.to_string().into()),
    ))
}

fn usage(pod: &str, cpu: Option<u32>, memory: Option<u32>) -> PodUsage {
    PodUsage {
        pod: pod.to_string(),
        cpu,
        memory,
    }
}

fn cell_at(h: &Harness, text: &str) -> ratatui::style::Style {
    let screen = h.screen();
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(text))
        .unwrap_or_else(|| panic!("{text} not on screen: {screen}"));
    let x = line[..line.find(text).unwrap()].chars().count();
    h.cell(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
        .style()
}

fn row_of(h: &Harness, text: &str) -> String {
    line_from_pod_column(h, text, 0)
}

fn under(h: &Harness, text: &str) -> String {
    line_from_pod_column(h, text, 1)
}

fn line_from_pod_column(h: &Harness, text: &str, offset: usize) -> String {
    let screen = h.screen();
    let lines: Vec<&str> = screen.lines().collect();
    let y = lines
        .iter()
        .position(|line| line.contains(text))
        .unwrap_or_else(|| panic!("{text} not on screen: {screen}"));
    let at = lines[y].find(text).unwrap();
    let border = lines[y][..at].rfind('│').unwrap();
    let x = lines[y][..border].chars().count() + 1;
    lines[y + offset]
        .chars()
        .skip(x)
        .collect::<String>()
        .trim_end_matches(['│', ' '])
        .to_string()
}
