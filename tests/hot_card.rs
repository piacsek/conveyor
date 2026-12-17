mod support;

use std::io;
use std::time::{Duration, UNIX_EPOCH};

use conveyor::app::{HotAsk, Input, MemoryTarget, Request};
use conveyor::config::{Config, Deploy, Icons, Newrelic, Repo};
use conveyor::model::builds::{Build, BuildStatus};
use conveyor::model::deployed::{Deployment, Pod, Rollout};
use conveyor::model::usage::ReplicaSetUsage;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use support::{Harness, NOW, build, builds, deployed, deployed_in, deployment, failed_in, key};

use conveyor::app::Stage;

#[test]
fn a_deployed_fetch_asks_new_relic_once_for_each_environment_with_a_cluster() {
    let mut h = watched(160);
    let mut dev = hot("dev", 29);
    dev.newrelic_cluster = None;

    h.run(vec![deployed(vec![dev, hot("prod", 26)])]).unwrap();

    assert_eq!(hot_requests(&h), vec![ask(0, "prod")]);
}

#[test]
fn a_failed_fetch_asks_nothing() {
    let mut h = watched(160);

    h.run(vec![
        deployed(vec![hot("prod", 26)]),
        answered(0, "prod", Ok(Vec::new())),
        failed_in(Stage::Deployed, 0, "kubectl did not answer"),
    ])
    .unwrap();

    assert_eq!(hot_requests(&h), vec![ask(0, "prod")]);
}

#[test]
fn a_fetch_while_the_read_is_in_flight_asks_nothing_more() {
    let mut h = watched(160);

    h.run(vec![
        deployed(vec![hot("prod", 26)]),
        deployed(vec![hot("prod", 26)]),
        answered(0, "prod", Ok(vec![current(Some(12), Some(41))])),
        deployed(vec![hot("prod", 26)]),
    ])
    .unwrap();

    assert_eq!(hot_requests(&h), vec![ask(0, "prod"), ask(0, "prod")]);
}

#[test]
fn another_tabs_fetch_asks_for_its_own_rows_and_its_answer_lands_there() {
    let mut h = two_tabs();

    h.run(vec![
        deployed_in(1, "worker", vec![hot("prod", 26)]),
        deployed(vec![hot("prod", 26)]),
        Ok(Input::Hot(
            HotAsk {
                tab: 1,
                target: target_in("worker", "prod"),
            },
            Ok(vec![current(Some(97), None)]),
        )),
    ])
    .unwrap();

    assert_eq!(
        hot_requests(&h)[0],
        HotAsk {
            tab: 1,
            target: target_in("worker", "prod"),
        }
    );
    assert_eq!(hot_requests(&h).len(), 2);
    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains("97%"), "{prod}");
}

#[test]
fn a_hot_cpu_shows_between_the_name_and_the_marker_in_red() {
    let mut h = watched(220);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(97), Some(84))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("CPU 97%   ↓3 staging · ↓4 · 5h"), "{prod}");
    assert!(!prod.contains("Mem"), "{prod}");
    assert_eq!(cell_at(&h, "CPU 97%").fg, Some(Color::Red));
}

#[test]
fn a_hot_memory_alone_shows_in_orange() {
    let mut h = watched(220);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(12), Some(88))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("Mem 88%   ↓3 staging · ↓4 · 5h"), "{prod}");
    assert!(!prod.contains("CPU"), "{prod}");
    assert_eq!(cell_at(&h, "Mem 88%").fg, Some(Color::Indexed(208)));
}

#[test]
fn both_resources_show_each_in_its_band() {
    let mut h = watched(220);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(134), Some(85))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(
        prod.ends_with("CPU 134%  Mem 85%   ↓3 staging · ↓4 · 5h"),
        "{prod}"
    );
    assert_eq!(cell_at(&h, "CPU 134%").fg, Some(Color::Red));
    assert_eq!(cell_at(&h, "Mem 85%").fg, Some(Color::Indexed(208)));
}

#[test]
fn under_nerd_icons_each_resource_is_its_icon() {
    let mut h = watched(220);
    h.app.config.ui.icons = Icons::Nerd;

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(95), Some(94))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(
        prod.ends_with("\u{f0e7} 95%  \u{f035b} 94%   ↓3 staging · ↓4 · 5h"),
        "{prod}"
    );
    assert_eq!(cell_at(&h, "\u{f0e7} 95%").fg, Some(Color::Red));
    assert_eq!(cell_at(&h, "\u{f035b} 94%").fg, Some(Color::Indexed(208)));
}

#[test]
fn under_85_the_card_is_as_before() {
    let mut h = watched(220);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(84), Some(84))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓3 staging · ↓4 · 5h"), "{prod}");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn only_the_replicaset_of_the_deployed_version_counts() {
    let mut h = watched(220);
    let mut prod = hot("prod", 26);
    prod.pods.push(pod("api-5b8f7c6d94-old01", 7));

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![
            usage("api-5b8f7c6d94", Some(99), Some(99)),
            current(Some(12), Some(88)),
        ]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("Mem 88%"), "{prod}");
    assert!(!prod.contains("99%"), "{prod}");
}

#[test]
fn without_a_pod_of_the_deployed_version_no_warning_shows() {
    let mut h = watched(220);
    let mut prod = hot("prod", 26);
    prod.pods = vec![pod("api-7d9c6b5f48-x2k9p", 7)];

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![current(Some(97), Some(97))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn a_failure_clears_the_last_reading() {
    let mut h = watched(220);
    let mut inputs = answered_on(staging_then_prod(), Ok(vec![current(Some(97), None)]));
    inputs.push(deployed(staging_then_prod()));
    inputs.push(answered(0, "prod", Err("newrelic not found on PATH")));

    h.run(inputs).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains('%'), "{prod}");
    assert!(!h.screen().contains("newrelic not found"), "{}", h.screen());
}

#[test]
fn a_later_fetch_keeps_the_last_reading_until_the_next_answer() {
    let mut h = watched(220);
    let mut inputs = answered_on(staging_then_prod(), Ok(vec![current(Some(97), None)]));
    inputs.push(deployed(staging_then_prod()));

    h.run(inputs).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("CPU 97%"), "{prod}");
}

#[test]
fn a_narrow_card_drops_the_gap_first() {
    let mut h = watched(160);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(97), Some(88))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("CPU 97%  Mem 88%   ↓4 · 5h"), "{prod}");
}

#[test]
fn a_narrower_card_drops_the_age_next() {
    let mut h = watched(136);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(97), Some(88))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("CPU 97%  Mem 88%   ↓4"), "{prod}");
}

#[test]
fn a_narrower_card_keeps_only_the_higher_resource() {
    let mut h = watched(100);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(88), Some(97))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" Mem 97%   ↓4"), "{prod}");
    assert!(!prod.contains("CPU"), "{prod}");
}

#[test]
fn the_narrowest_card_drops_the_warning_and_keeps_the_name_and_the_count() {
    let mut h = watched(68);

    h.run(answered_on(
        staging_then_prod(),
        Ok(vec![current(Some(88), Some(97))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" ↓4"), "{prod}");
    assert!(prod.contains(" prod "), "{prod}");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn a_card_rolling_out_keeps_the_counts_before_the_warning() {
    let mut h = watched(100);
    let mut prod = hot("prod", 26);
    prod.rollout = Some(Rollout {
        desired: 3,
        updated: 1,
        ready: 3,
        available: 3,
        ..Rollout::default()
    });

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![current(Some(88), Some(97))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" Mem 97%   1/3"), "{prod}");
    assert!(!prod.contains("CPU"), "{prod}");
}

#[test]
fn a_pod_whose_name_kubernetes_cut_short_matches_through_its_owner() {
    let mut h = watched(220);
    let mut prod = hot("prod", 26);
    let mut cut = pod(
        "payments-reconciliation-ledger-export-worker-eu6c4d9bz7x2q",
        26,
    );
    cut.owner = Some("payments-reconciliation-ledger-export-worker-eu-west-6c4d9b".to_string());
    prod.pods = vec![cut];

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![usage(
            "payments-reconciliation-ledger-export-worker-eu-west-6c4d9b",
            Some(99),
            None,
        )]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("CPU 99%"), "{prod}");
}

#[test]
fn a_pod_without_a_replicaset_owner_gives_no_warning() {
    let mut h = watched(220);
    let mut prod = hot("prod", 26);
    for pod in &mut prod.pods {
        pod.owner = None;
    }

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![current(Some(97), Some(97))]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn a_failed_fetch_of_the_tab_clears_its_warning() {
    let mut h = watched(220);
    let mut inputs = answered_on(staging_then_prod(), Ok(vec![current(Some(97), None)]));
    inputs.push(failed_in(Stage::Deployed, 0, "kubectl did not answer"));

    h.run(inputs).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn an_answer_in_flight_when_the_tab_fails_is_dropped() {
    let mut h = watched(220);

    h.run(vec![
        builds(main_builds()),
        deployed(staging_then_prod()),
        failed_in(Stage::Deployed, 0, "kubectl did not answer"),
        answered(0, "prod", Ok(vec![current(Some(97), None)])),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(!prod.contains('%'), "{prod}");
}

#[test]
fn another_tabs_failed_fetch_keeps_this_tabs_warning() {
    let mut h = two_tabs();
    let mut inputs = answered_on(staging_then_prod(), Ok(vec![current(Some(97), None)]));
    inputs.push(failed_in(Stage::Deployed, 1, "kubectl did not answer"));

    h.run(inputs).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("CPU 97%"), "{prod}");
}

#[test]
fn a_newer_pod_without_an_owner_does_not_hide_the_replicaset() {
    let mut h = watched(220);
    let mut prod = hot("prod", 26);
    let mut older = pod("api-7d9c6b5f48-x2k9p", 26);
    older.started_at = Some(UNIX_EPOCH + Duration::from_secs(NOW - 3600));
    let mut copy = pod("api-debug", 26);
    copy.owner = None;
    copy.started_at = Some(UNIX_EPOCH + Duration::from_secs(NOW - 60));
    prod.pods = vec![older, copy];

    h.run(answered_on(
        vec![hot("staging", 29), prod],
        Ok(vec![current(Some(97), None)]),
    ))
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("CPU 97%"), "{prod}");
}

#[test]
fn zen_keeps_the_warning_on_the_title_row() {
    let mut h = watched(220);
    let mut inputs = answered_on(staging_then_prod(), Ok(vec![current(Some(97), None)]));
    inputs.push(key(KeyCode::Char('Z')));

    h.run(inputs).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("CPU 97%   ↓3 staging · ↓4 · 5h"), "{prod}");
}

fn watched(width: u16) -> Harness {
    let mut config = Config {
        newrelic: Newrelic {
            account_id: Some(1234567),
        },
        ..Config::default()
    };
    config.ui.min_column_width = 10;
    Harness::with_config(width, 20, config)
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
    Harness::with_config(160, 20, config)
}

fn staging_then_prod() -> Vec<Deployment> {
    vec![hot("staging", 29), hot("prod", 26)]
}

fn hot(env: &str, sha_seed: u64) -> Deployment {
    let mut row = deployment(env, sha_seed, None);
    row.namespace = "web".to_string();
    row.deployment = "api".to_string();
    row.target = format!("ctx / web / api / {env}");
    row.newrelic_cluster = Some("acme-prod".to_string());
    row.pods = vec![
        pod("api-7d9c6b5f48-x2k9p", sha_seed),
        pod("api-7d9c6b5f48-q8m3d", sha_seed),
    ];
    row
}

fn pod(name: &str, sha_seed: u64) -> Pod {
    Pod {
        name: name.to_string(),
        phase: "Running".to_string(),
        ready: true,
        sha: Some(format!("{sha_seed:040x}")),
        owner: name.rsplit_once('-').map(|(set, _)| set.to_string()),
        ..Pod::default()
    }
}

fn answered_on(
    rows: Vec<Deployment>,
    result: Result<Vec<ReplicaSetUsage>, &str>,
) -> Vec<io::Result<Input>> {
    vec![
        builds(main_builds()),
        deployed(rows),
        answered(0, "prod", result),
    ]
}

fn main_builds() -> Vec<Build> {
    (26..=30)
        .rev()
        .map(|run| {
            let mut build = build(run, BuildStatus::Success, None);
            build.created_at = Some(match run {
                30 => UNIX_EPOCH + Duration::from_secs(NOW - 45 * 60),
                27 => UNIX_EPOCH + Duration::from_secs(NOW - 5 * 3600),
                _ => UNIX_EPOCH + Duration::from_secs(NOW - 2 * 86_400),
            });
            build
        })
        .collect()
}

fn target_in(system: &str, env: &str) -> MemoryTarget {
    MemoryTarget {
        env: env.to_string(),
        system: system.to_string(),
        target: format!("ctx / web / api / {env}"),
        account_id: 1234567,
        cluster: "acme-prod".to_string(),
        namespace: "web".to_string(),
        deployment: "api".to_string(),
    }
}

fn ask(tab: usize, env: &str) -> HotAsk {
    HotAsk {
        tab,
        target: target_in("api", env),
    }
}

fn answered(
    tab: usize,
    env: &str,
    result: Result<Vec<ReplicaSetUsage>, &str>,
) -> io::Result<Input> {
    Ok(Input::Hot(
        ask(tab, env),
        result.map_err(|err| err.to_string().into()),
    ))
}

fn hot_requests(h: &Harness) -> Vec<HotAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Hot(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
}

fn current(cpu: Option<u32>, memory: Option<u32>) -> ReplicaSetUsage {
    usage("api-7d9c6b5f48", cpu, memory)
}

fn usage(replicaset: &str, cpu: Option<u32>, memory: Option<u32>) -> ReplicaSetUsage {
    ReplicaSetUsage {
        replicaset: replicaset.to_string(),
        cpu,
        memory,
    }
}

fn card_line(screen: &str, env: &str) -> String {
    let deployed: String = screen
        .lines()
        .map(|line| {
            let width = line.chars().count() / 4;
            line.chars().skip(3 * width).collect::<String>()
        })
        .find(|line| line.contains(&format!(" {env} ")))
        .unwrap_or_default();
    deployed.trim_end_matches(['│', ' ']).to_string()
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
