use std::io;

use conveyor::app::{Input, MemoryAsk, MemoryTarget};
use conveyor::config::{Config, Newrelic};
use conveyor::model::memory::{PodMemory, Resource, Sample};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use crate::support::{Harness, NOW, deployed_in, deployment, key};

#[test]
fn d_shows_the_pods_grouped_by_deploy_beside_the_chart() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("│ 5b8c7d9e4 "), "{screen}");
    assert!(screen.contains("│   a1b2c ━"), "{screen}");
    assert!(screen.contains("│   d3e4f ━"), "{screen}");
    assert!(screen.contains("│ 7c9d8b6f5 ▾ 07:18 "), "{screen}");
    assert!(screen.contains("│   m8w3z "), "{screen}");
    assert!(screen.contains("│   x2k4q "), "{screen}");
}

#[test]
fn groups_run_oldest_first_and_pods_by_name_inside_them() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-1a2b3c4d5-zz999", 30, 60),
        ran("api-1a2b3c4d5-aa111", 31, 60),
        ran("api-9f8e7d6c5-k7j6h", 0, 32),
    ]))
    .unwrap();

    let screen = h.screen();
    let old = line_of(&screen, "│ 9f8e7d6c5 ");
    let new = line_of(&screen, "│ 1a2b3c4d5 ▾ 07:30 ");
    assert!(old < new, "{screen}");
    assert!(
        line_of(&screen, "│   aa111 ") < line_of(&screen, "│   zz999 "),
        "{screen}"
    );
}

#[test]
fn a_replaced_pod_ends_in_a_dim_tip_where_its_samples_end() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    let (x, y) = bar_end(&h, "a1b2c");
    assert_eq!(h.cell(x, y).symbol(), "╸");
    assert_eq!(h.cell(x, y).fg, Color::DarkGray);
    assert_eq!(h.cell(x + 1, y).symbol(), " ");
}

#[test]
fn a_running_pod_reaches_the_latest_minute_in_its_chart_colour() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    let (x, y) = bar_end(&h, "m8w3z");
    assert_eq!(h.cell(x, y).symbol(), "━");
    assert_eq!(h.cell(x, y).fg, Color::Cyan);
    assert_eq!(h.cell(x + 2, y).symbol(), "│");
}

#[test]
fn a_later_pod_starts_its_bar_later() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    assert!(bar_start(&h, "a1b2c") < bar_start(&h, "m8w3z"));
    assert!(bar_start(&h, "m8w3z") < bar_start(&h, "x2k4q"));
}

#[test]
fn the_timeline_carries_the_charts_time_labels() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    let axis = &screen.lines().nth(line_of(&screen, "│ Pods ") + 1).unwrap();
    assert!(axis.contains("07:00"), "{screen}");
    assert!(axis.contains("07:29"), "{screen}");
    assert!(axis.contains("07:59"), "{screen}");
}

#[test]
fn the_legend_is_hidden_while_the_split_is_open() {
    let mut h = sized(160, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    assert!(!screen.contains("2 replaced"), "{screen}");
    assert!(!screen.contains("━ api-7c9d8b6f5-m8w3z"), "{screen}");
    assert!(screen.contains("read at 08:00:00"), "{screen}");
}

#[test]
fn d_again_closes_the_split() {
    let mut h = sized(160, 30);
    let mut inputs = split(deploy());
    inputs.push(key(KeyCode::Char('d')));

    h.run(inputs).unwrap();

    let screen = h.screen();
    assert!(!screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("━ 2 replaced"), "{screen}");
}

#[test]
fn the_split_stays_open_across_a_switch_and_a_re_read() {
    let mut h = sized(160, 30);
    let mut inputs = split(deploy());
    inputs.push(key(KeyCode::Char('l')));
    inputs.push(Ok(Input::Memory(ask(Resource::Cpu, 2), Ok(deploy()))));
    inputs.push(key(KeyCode::Char('r')));
    inputs.push(Ok(Input::Memory(ask(Resource::Cpu, 3), Ok(deploy()))));

    h.run(inputs).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("│ 7c9d8b6f5 ▾ 07:18 "), "{screen}");
}

#[test]
fn the_next_popup_opens_without_the_split() {
    let mut h = sized(160, 30);
    let mut inputs = split(deploy());
    inputs.push(key(KeyCode::Esc));
    inputs.push(key(KeyCode::Char('S')));
    inputs.push(key(KeyCode::Char('g')));
    inputs.push(Ok(Input::Memory(ask(Resource::Memory, 2), Ok(deploy()))));

    h.run(inputs).unwrap();

    let screen = h.screen();
    assert!(!screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("━ 2 replaced"), "{screen}");
}

#[test]
fn the_split_popup_grows_to_twice_the_usual_width() {
    let mut h = sized(200, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    let line = screen
        .lines()
        .find(|line| line.contains("read at 08:00:00"))
        .unwrap();
    let from = line.find("│ read at").unwrap() + '│'.len_utf8();
    let inside = line[from..].split('│').next().unwrap();
    assert_eq!(inside.chars().count(), 158, "{screen}");
}

#[test]
fn a_body_too_narrow_for_both_halves_shows_the_timeline_alone() {
    let mut h = sized(54, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("│ 7c9d8b6f5 ▾ 07:18 "), "{screen}");
    assert!(!screen.contains("│ 0% "), "{screen}");
}

#[test]
fn at_the_narrowest_split_both_halves_show() {
    let mut h = sized(55, 30);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ Pods "), "{screen}");
    assert!(screen.contains("│ 0% "), "{screen}");
}

#[test]
fn rows_past_the_popups_room_fold_into_a_count_of_pods() {
    let mut h = sized(160, 14);
    let pods = (0..12)
        .map(|index| ran(&format!("api-7c9d8b6f5-p{index:02}"), 0, 60))
        .collect();

    h.run(split(pods)).unwrap();

    let screen = h.screen();
    assert!(screen.contains("│   p04 "), "{screen}");
    assert!(!screen.contains("│   p05 "), "{screen}");
    assert!(screen.contains("│ +7 more "), "{screen}");
}

#[test]
fn the_hint_lists_d() {
    let mut h = sized(160, 30);

    h.run(answered(deploy())).unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("h/l resource · d pods · r re-read · Esc close"),
        "{screen}"
    );
}

#[test]
fn with_nothing_reported_lately_every_bar_ends_in_a_dim_tip() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-7c9d8b6f5-m8w3z", 0, 50),
        ran("api-7c9d8b6f5-x2k4q", 0, 50),
    ]))
    .unwrap();

    let (x, y) = bar_end(&h, "m8w3z");
    assert_eq!(h.cell(x, y).symbol(), "╸");
    assert_eq!(h.cell(x, y).fg, Color::DarkGray);
    let (x, y) = bar_end(&h, "x2k4q");
    assert_eq!(h.cell(x, y).symbol(), "╸");
    assert_eq!(h.cell(x, y).fg, Color::DarkGray);
}

#[test]
fn one_pod_shows_its_group_and_its_bar() {
    let mut h = sized(160, 30);

    h.run(split(vec![ran("api-7c9d8b6f5-x2k4q", 0, 60)]))
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ 7c9d8b6f5 "), "{screen}");
    assert!(!screen.contains("▾"), "{screen}");
    assert!(screen.contains("│   x2k4q ━━"), "{screen}");
}

#[test]
fn a_body_too_short_for_the_chart_still_shows_the_pods() {
    let mut h = sized(160, 10);

    h.run(split(deploy())).unwrap();

    let screen = h.screen();
    assert!(screen.contains("too short for the chart"), "{screen}");
    assert!(screen.contains("│ 5b8c7d9e4 "), "{screen}");
}

#[test]
fn groups_already_there_at_the_windows_start_show_no_time() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-5b8c7d9e4-a1b2c", 0, 60),
        ran("api-7c9d8b6f5-m8w3z", 0, 60),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ 5b8c7d9e4 "), "{screen}");
    assert!(screen.contains("│ 7c9d8b6f5 "), "{screen}");
    assert!(!screen.contains("▾"), "{screen}");
}

#[test]
fn a_group_missing_its_first_minute_shows_no_time() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-5b8c7d9e4-a1b2c", 0, 60),
        ran("api-7c9d8b6f5-m8w3z", 1, 60),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ 7c9d8b6f5 "), "{screen}");
    assert!(!screen.contains("▾"), "{screen}");
}

#[test]
fn a_group_starting_three_minutes_in_shows_no_time() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-5b8c7d9e4-a1b2c", 0, 60),
        ran("api-7c9d8b6f5-m8w3z", 3, 60),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ 7c9d8b6f5 "), "{screen}");
    assert!(!screen.contains("▾"), "{screen}");
}

#[test]
fn a_group_starting_four_minutes_in_shows_its_time() {
    let mut h = sized(160, 30);

    h.run(split(vec![
        ran("api-5b8c7d9e4-a1b2c", 0, 60),
        ran("api-7c9d8b6f5-m8w3z", 4, 60),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ 7c9d8b6f5 ▾ 07:04 "), "{screen}");
}

fn sized(width: u16, height: u16) -> Harness {
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(7),
        },
        ..Config::default()
    };
    Harness::with_config(width, height, config)
}

fn split(pods: Vec<PodMemory>) -> Vec<io::Result<Input>> {
    let mut inputs = answered(pods);
    inputs.push(key(KeyCode::Char('d')));
    inputs
}

fn answered(pods: Vec<PodMemory>) -> Vec<io::Result<Input>> {
    let mut row = deployment("prod", 2, None);
    row.namespace = "web".to_string();
    row.deployment = "api".to_string();
    row.target = "ctx / web / api".to_string();
    row.newrelic_cluster = Some("acme-prod".to_string());
    vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed_in(0, "acme", vec![row]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
        Ok(Input::Memory(ask(Resource::Memory, 1), Ok(pods))),
    ]
}

fn ask(resource: Resource, serial: u64) -> MemoryAsk {
    MemoryAsk {
        target: MemoryTarget {
            env: "prod".to_string(),
            system: "acme".to_string(),
            target: "ctx / web / api".to_string(),
            account_id: 7,
            cluster: "acme-prod".to_string(),
            namespace: "web".to_string(),
            deployment: "api".to_string(),
        },
        resource,
        serial,
    }
}

fn deploy() -> Vec<PodMemory> {
    vec![
        ran("api-5b8c7d9e4-a1b2c", 0, 20),
        ran("api-5b8c7d9e4-d3e4f", 0, 21),
        ran("api-7c9d8b6f5-m8w3z", 18, 60),
        ran("api-7c9d8b6f5-x2k4q", 19, 60),
    ]
}

fn ran(name: &str, from: i64, to: i64) -> PodMemory {
    PodMemory {
        pod: name.to_string(),
        samples: (from..to)
            .map(|minute| Sample {
                at: i64::try_from(NOW).unwrap() - 3600 + 60 * minute,
                hundredths: 3000 + u32::try_from(minute).unwrap() * 10,
            })
            .collect(),
    }
}

fn line_of(screen: &str, text: &str) -> usize {
    screen
        .lines()
        .position(|line| line.contains(text))
        .unwrap_or_else(|| panic!("{text} not on screen: {screen}"))
}

fn bar_start(h: &Harness, pod: &str) -> u16 {
    let screen = h.screen();
    let line = screen
        .lines()
        .nth(line_of(&screen, &format!("│   {pod} ")))
        .unwrap();
    let at = line.find(&format!("   {pod} ")).unwrap();
    let after = line[..at].chars().count() + 3 + pod.len();
    let start = line
        .chars()
        .skip(after)
        .position(|c| c == '━' || c == '╸')
        .unwrap();
    u16::try_from(after + start).unwrap()
}

fn bar_end(h: &Harness, pod: &str) -> (u16, u16) {
    let screen = h.screen();
    let y = line_of(&screen, &format!("│   {pod} "));
    let line = screen.lines().nth(y).unwrap();
    let x = line
        .chars()
        .enumerate()
        .filter(|(_, c)| *c == '━' || *c == '╸')
        .map(|(x, _)| x)
        .last()
        .unwrap();
    (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
}
