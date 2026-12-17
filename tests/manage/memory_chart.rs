use std::io;

use conveyor::app::{Input, MemoryAsk, MemoryTarget};
use conveyor::config::{Config, Newrelic};
use conveyor::model::memory::{PodMemory, Resource, Sample};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use crate::support::{Harness, NOW, deployed, deployment, key};

#[test]
fn the_chart_names_each_pod_and_when_it_was_read() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        pod("api-7c9d8b6f5-m8w3z", 2000),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ api-7c9d8b6f5-m8w3z"),
        "{screen}"
    );
    assert!(screen.contains("read at 08:00:00"), "{screen}");
}

#[test]
fn the_x_axis_carries_the_hour_in_time_labels() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![pod("api-7c9d8b6f5-x2k4q", 4000)]))
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("07:00"), "{screen}");
    assert!(screen.contains("07:29"), "{screen}");
    assert!(screen.contains("07:59"), "{screen}");
}

#[test]
fn the_y_axis_is_scaled_to_the_highest_sample() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![pod("api-7c9d8b6f5-x2k4q", 4000)]))
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("50%"), "{screen}");
    assert!(screen.contains("25%"), "{screen}");
    assert!(!screen.contains("100%"), "{screen}");
}

#[test]
fn the_chart_draws_braille() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![pod("api-7c9d8b6f5-x2k4q", 4000)]))
        .unwrap();

    let screen = h.screen();
    assert!(
        screen
            .chars()
            .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)),
        "{screen}"
    );
}

#[test]
fn a_pod_name_wider_than_the_popup_keeps_its_end() {
    let mut h = sized(32, 30);
    let name = "api-a-very-long-deployment-name-7c9d8b6f5-x2k4q";

    h.run(chart_of(vec![pod(name, 4000)])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("━ …ment-name-7c9d8b6f5-x2k4q"), "{screen}");
}

#[test]
fn a_popup_too_narrow_for_the_chart_says_so() {
    let mut h = sized(26, 30);

    h.run(chart_of(vec![pod("api-1", 4000)])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("too narrow for the"), "{screen}");
}

#[test]
fn a_popup_too_short_for_the_chart_says_so() {
    let mut h = sized(160, 9);

    h.run(chart_of(vec![pod("api-1", 4000)])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("too short for the chart"), "{screen}");
}

#[test]
fn pods_past_the_legends_room_fold_into_a_count_and_the_chart_keeps_its_rows() {
    let mut h = sized(160, 17);

    h.run(chart_of(pods(30))).unwrap();

    let screen = h.screen();
    assert!(screen.contains("━ api-7c9d8b6f5-p17  +12 more"), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-p18"), "{screen}");
    assert!(!screen.contains("too short for the chart"), "{screen}");
}

#[test]
fn at_the_narrowest_width_the_count_takes_the_last_legend_line_alone() {
    let mut h = sized(28, 17);

    h.run(chart_of(pods(30))).unwrap();

    let screen = h.screen();
    assert!(screen.contains("━ api-7c9d8b6f5-p04"), "{screen}");
    assert!(screen.contains("│ +25 more"), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-p05"), "{screen}");
    assert!(!screen.contains("too short for the chart"), "{screen}");
}

#[test]
fn replaced_pods_share_one_legend_entry_after_the_running_ones() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        replaced("api-5b8c7d9e4-a1b2c", 3000),
        pod("api-7c9d8b6f5-x2k4q", 4000),
        replaced("api-5b8c7d9e4-d3e4f", 3500),
        pod("api-7c9d8b6f5-m8w3z", 2000),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ api-7c9d8b6f5-m8w3z  ━ 2 replaced"),
        "{screen}"
    );
    assert!(!screen.contains("api-5b8c7d9e4-a1b2c"), "{screen}");
    assert!(!screen.contains("api-5b8c7d9e4-d3e4f"), "{screen}");
}

#[test]
fn with_every_pod_running_the_legend_has_no_replaced_entry() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        pod("api-7c9d8b6f5-m8w3z", 2000),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(!screen.contains("replaced"), "{screen}");
}

#[test]
fn colours_go_to_running_pods_only() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        replaced("api-5b8c7d9e4-a1b2c", 3000),
        pod("api-7c9d8b6f5-x2k4q", 4000),
    ]))
    .unwrap();

    assert_eq!(mark_colour(&h, "api-7c9d8b6f5-x2k4q"), Color::Cyan);
    assert_eq!(mark_colour(&h, "1 replaced"), Color::DarkGray);
}

#[test]
fn replaced_pods_are_drawn_in_grey() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        replaced("api-5b8c7d9e4-a1b2c", 1000),
    ]))
    .unwrap();

    assert!(braille_colours(&h).contains(&Color::DarkGray));
}

#[test]
fn a_running_pod_is_drawn_over_a_replaced_one_where_they_cross() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        replaced("api-5b8c7d9e4-a1b2c", 4000),
        pod("api-7c9d8b6f5-x2k4q", 4000),
    ]))
    .unwrap();

    assert!(!braille_colours(&h).contains(&Color::DarkGray));
}

#[test]
fn the_fold_counts_the_replaced_pods_it_hides() {
    let mut h = sized(160, 17);
    let mut all = pods(30);
    all.extend((0..5).map(|index| replaced(&format!("api-5b8c7d9e4-r{index:02}"), 1000)));

    h.run(chart_of(all)).unwrap();

    let screen = h.screen();
    assert!(screen.contains("━ api-7c9d8b6f5-p17  +17 more"), "{screen}");
    assert!(!screen.contains("replaced"), "{screen}");
}

#[test]
fn a_pod_missing_only_the_newest_minute_is_still_running() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        missing_newest("api-7c9d8b6f5-m8w3z", 2000, 1),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ api-7c9d8b6f5-m8w3z"),
        "{screen}"
    );
    assert!(!screen.contains("replaced"), "{screen}");
}

#[test]
fn a_pod_missing_the_newest_two_minutes_is_still_running() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        missing_newest("api-7c9d8b6f5-m8w3z", 2000, 2),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ api-7c9d8b6f5-m8w3z"),
        "{screen}"
    );
    assert!(!screen.contains("replaced"), "{screen}");
}

#[test]
fn a_pod_whose_last_sample_is_four_minutes_before_the_read_is_replaced() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        pod("api-7c9d8b6f5-x2k4q", 4000),
        missing_newest("api-7c9d8b6f5-m8w3z", 2000, 3),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("━ api-7c9d8b6f5-x2k4q  ━ 1 replaced"),
        "{screen}"
    );
    assert!(!screen.contains("api-7c9d8b6f5-m8w3z"), "{screen}");
}

#[test]
fn with_nothing_reported_lately_every_pod_counts_as_replaced() {
    let mut h = sized(160, 30);

    h.run(chart_of(vec![
        missing_newest("api-7c9d8b6f5-x2k4q", 4000, 10),
        missing_newest("api-7c9d8b6f5-m8w3z", 2000, 10),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("│ ━ 2 replaced "), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-x2k4q"), "{screen}");
    assert!(!screen.contains("api-7c9d8b6f5-m8w3z"), "{screen}");
    assert!(!braille_colours(&h).contains(&Color::Cyan));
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

fn chart_of(pods: Vec<PodMemory>) -> Vec<io::Result<Input>> {
    let mut row = deployment("prod", 2, None);
    row.deployment = "api".to_string();
    row.newrelic_cluster = Some("acme-prod".to_string());
    row.namespace = "web".to_string();
    let target = MemoryTarget {
        env: "prod".to_string(),
        system: "api".to_string(),
        target: row.target.clone(),
        account_id: 7,
        cluster: "acme-prod".to_string(),
        namespace: "web".to_string(),
        deployment: "api".to_string(),
    };
    vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![row]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
        Ok(Input::Memory(
            MemoryAsk {
                target,
                resource: Resource::Memory,
                serial: 1,
            },
            Ok(pods),
        )),
    ]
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

fn replaced(name: &str, base: u32) -> PodMemory {
    let mut pod = pod(name, base);
    pod.samples.truncate(20);
    pod
}

fn missing_newest(name: &str, base: u32, minutes: usize) -> PodMemory {
    let mut pod = pod(name, base);
    pod.samples.truncate(60 - minutes);
    pod
}

fn pods(count: u32) -> Vec<PodMemory> {
    (0..count)
        .map(|index| pod(&format!("api-7c9d8b6f5-p{index:02}"), 2000 + index * 50))
        .collect()
}

fn mark_colour(h: &Harness, entry: &str) -> Color {
    let screen = h.screen();
    let (y, x) = screen
        .lines()
        .enumerate()
        .find_map(|(y, line)| {
            line.find(&format!("━ {entry}"))
                .map(|at| (y, line[..at].chars().count()))
        })
        .unwrap_or_else(|| panic!("{entry} not on screen: {screen}"));
    h.cell(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
        .fg
}

fn braille_colours(h: &Harness) -> Vec<Color> {
    let screen = h.screen();
    screen
        .lines()
        .enumerate()
        .flat_map(|(y, line)| {
            line.chars()
                .enumerate()
                .filter(|(_, c)| ('\u{2801}'..='\u{28ff}').contains(c))
                .map(move |(x, _)| (x, y))
                .collect::<Vec<_>>()
        })
        .map(|(x, y)| {
            h.cell(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
                .fg
        })
        .collect()
}
