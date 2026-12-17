use std::io;

use conveyor::app::{Input, MemoryAsk, MemoryTarget};
use conveyor::config::{Config, Newrelic};
use conveyor::model::memory::{PodMemory, Resource, Sample};
use ratatui::crossterm::event::KeyCode;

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

fn pods(count: u32) -> Vec<PodMemory> {
    (0..count)
        .map(|index| pod(&format!("api-7c9d8b6f5-p{index:02}"), 2000 + index * 50))
        .collect()
}
