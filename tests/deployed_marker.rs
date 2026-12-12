mod support;

use std::time::{Duration, UNIX_EPOCH};

use conveyor::app::{Input, Request};
use conveyor::config::Config;
use conveyor::model::builds::{Build, BuildStatus, parse_run};
use conveyor::model::deployed::{Comparison, Deployment, Rollout};
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;
use support::{
    Harness, NOW, behind_by, build, builds, compare_ask, compared, condition, deployed, deployment,
    key, tick_at,
};

#[test]
fn a_card_behind_main_says_how_long_ago_the_oldest_merge_it_lacks_was_created() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![builds(main_builds()), deployed(staging_then_prod())])
        .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.ends_with("↓1 · 45m"), "{staging}");
}

#[test]
fn a_card_older_than_the_loaded_builds_asks_github_how_far_behind_the_oldest_one_it_is() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0], compare_ask(7, 26));
}

#[test]
fn a_card_github_counts_continues_the_count_of_the_loaded_builds_with_its_age() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("◐ prod"), "{prod}");
    assert!(prod.ends_with("↓54 · 3d"), "{prod}");
}

#[test]
fn a_card_github_counts_names_its_gap_to_a_listed_card_before_it() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![
            deployment("staging", 29, None),
            deployment("prod", 7, None),
        ]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓53 staging · ↓54 · 3d"), "{prod}");
}

#[test]
fn a_card_on_a_sha_off_main_keeps_the_grey_circle() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("preview", 7, None)]),
        compared(7, 26, Ok(Comparison::OffBranch)),
    ])
    .unwrap();

    let preview = card_line(&h.screen(), "preview");
    assert!(preview.contains("○ preview"), "{preview}");
    assert!(!preview.contains('↓'), "{preview}");
}

#[test]
fn a_card_newer_than_the_oldest_loaded_build_without_one_of_its_own_shows_no_count() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(Comparison::Newer)),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("○ prod"), "{prod}");
    assert!(!prod.contains('↓'), "{prod}");
}

#[test]
fn a_failed_compare_keeps_the_grey_circle_and_is_asked_again_on_the_next_refresh() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("HTTP 502")),
        builds(main_builds()),
    ])
    .unwrap();
    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("○ prod"), "{prod}");
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![deployed(vec![deployment("prod", 7, None)])])
        .unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn a_sha_github_does_not_know_is_not_compared_again() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Err("GitHub does not know commit 00000000")),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn a_rate_limited_compare_waits_before_it_is_asked_again() {
    let mut h = Harness::with_size(160, 20);
    let limited = Failure::said_by_gh("gh: API rate limit exceeded (HTTP 403)".to_string());

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        Ok(Input::Compared(compare_ask(7, 26), Err(limited))),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![
        tick_at(NOW + 120),
        deployed(vec![deployment("prod", 7, None)]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 2);
}

#[test]
fn environments_are_compared_one_at_a_time_so_a_rate_limit_stops_the_rest() {
    let mut h = Harness::with_size(160, 20);
    let limited = Failure::said_by_gh("gh: API rate limit exceeded (HTTP 403)".to_string());

    h.run(vec![
        builds(main_builds()),
        deployed(vec![
            deployment("prod", 7, None),
            deployment("uat", 8, None),
        ]),
    ])
    .unwrap();
    assert_eq!(compares(&h).len(), 1);

    h.run(vec![Ok(Input::Compared(compare_ask(7, 26), Err(limited)))])
        .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn an_answer_for_a_build_that_left_the_list_is_asked_again_at_once() {
    let mut h = Harness::with_size(160, 20);
    let mut shifted = main_builds();
    shifted.insert(0, build(31, BuildStatus::Success, None));
    shifted.pop();

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        builds(shifted),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
    ])
    .unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[1], compare_ask(7, 27));
}

#[test]
fn an_unchanged_environment_is_not_compared_again() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
        deployed(vec![deployment("prod", 7, None)]),
        builds(main_builds()),
    ])
    .unwrap();

    let asks = compares(&h);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0], compare_ask(7, 26));
}

#[test]
fn a_new_main_build_that_keeps_the_oldest_one_adds_to_the_count_without_a_call() {
    let mut h = Harness::with_size(160, 20);
    let mut newer = main_builds();
    newer.insert(0, build(31, BuildStatus::Success, None));

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
        builds(newer),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓55 · 3d"), "{prod}");
    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn a_new_main_build_that_pushes_the_oldest_one_out_keeps_the_count_while_it_compares_again() {
    let mut h = Harness::with_size(160, 20);
    let mut shifted = main_builds();
    shifted.insert(0, build(31, BuildStatus::Success, None));
    shifted.pop();

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
        builds(shifted),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓55 · 3d"), "{prod}");
    let asks = compares(&h);
    assert_eq!(asks.len(), 2);
    assert_eq!(asks[1], compare_ask(7, 27));
}

#[test]
fn a_compared_card_that_fails_to_read_keeps_its_count_and_is_not_compared_again() {
    let mut unreadable = deployment("prod", 7, None);
    unreadable.error = Some("kubectl did not answer within 15s".to_string().into());
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("prod", 7, None)]),
        compared(7, 26, Ok(behind_by(50, 3 * 86_400))),
        deployed(vec![unreadable]),
    ])
    .unwrap();
    let prod = card_line(&h.screen(), "prod");
    assert!(prod.contains("↓54"), "{prod}");

    h.run(vec![deployed(vec![deployment("prod", 7, None)])])
        .unwrap();

    assert_eq!(compares(&h).len(), 1);
}

#[test]
fn an_environment_in_the_loaded_builds_or_in_error_is_not_compared() {
    let mut unreadable = deployment("prod", 7, None);
    unreadable.error = Some("kubectl did not answer within 15s".to_string().into());
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("staging", 28, None), unreadable]),
    ])
    .unwrap();

    assert_eq!(compares(&h).len(), 0);
}

#[test]
fn a_rerun_of_the_oldest_missing_build_does_not_make_the_card_younger() {
    let mut rerun = parse_run(&serde_json::json!({
        "id": 1030,
        "run_number": 30,
        "run_attempt": 2,
        "status": "completed",
        "conclusion": "success",
        "head_sha": format!("{:040x}", 30),
        "created_at": "2027-01-15T03:00:00Z",
        "run_started_at": "2027-01-15T07:59:00Z",
    }))
    .unwrap();
    rerun.url = "https://github.com/acme/webapp/actions/runs/1030".to_string();
    let mut runs = main_builds();
    runs[0] = rerun;
    let mut h = Harness::with_size(160, 20);

    h.run(vec![builds(runs), deployed(staging_then_prod())])
        .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.ends_with("↓1 · 5h"), "{staging}");
}

#[test]
fn a_card_behind_the_environment_listed_before_it_names_the_gap() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![builds(main_builds()), deployed(staging_then_prod())])
        .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓3 staging · ↓4 · 5h"), "{prod}");
}

#[test]
fn a_card_at_main_shows_no_age() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![deployment("staging", 30, None)]),
    ])
    .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.ends_with("at main"), "{staging}");
}

#[test]
fn a_card_level_with_or_ahead_of_the_one_before_it_shows_no_gap() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![
            deployment("staging", 26, None),
            deployment("prod", 29, None),
            deployment("uat", 29, None),
        ]),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓1 · 45m"), "{prod}");
    let uat = card_line(&h.screen(), "uat");
    assert!(uat.ends_with("↓1 · 45m"), "{uat}");
}

#[test]
fn a_card_after_one_whose_position_is_unknown_shows_no_gap() {
    let mut unknown = deployment("staging", 99, None);
    unknown.sha = None;
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![unknown, deployment("prod", 26, None)]),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓4 · 5h"), "{prod}");
}

#[test]
fn a_card_after_one_that_failed_to_read_shows_no_gap() {
    let mut stale = deployment("staging", 29, None);
    stale.error = Some("ERROR: Active profile expired.".to_string().into());
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![stale, deployment("prod", 26, None)]),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓4 · 5h"), "{prod}");
    assert!(!prod.contains("staging"), "{prod}");
}

#[test]
fn the_gap_is_to_the_environment_listed_before_even_when_the_filter_hides_it() {
    let mut h = Harness::with_size(160, 20);
    h.run(vec![builds(main_builds()), deployed(staging_then_prod())])
        .unwrap();
    h.run(focus_deployed()).unwrap();

    h.run(typed_filter("prod")).unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓3 staging · ↓4 · 5h"), "{prod}");
}

#[test]
fn a_narrow_card_drops_the_gap_first() {
    let mut h = Harness::with_config(92, 20, narrow_columns());

    h.run(vec![builds(main_builds()), deployed(staging_then_prod())])
        .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with("↓4 · 5h"), "{prod}");
    assert!(!prod.contains("staging"), "{prod}");
}

#[test]
fn a_narrower_card_drops_the_age_too() {
    let mut h = Harness::with_config(68, 20, narrow_columns());

    h.run(vec![builds(main_builds()), deployed(staging_then_prod())])
        .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" ↓4"), "{prod}");
    assert!(!prod.contains("5h"), "{prod}");
}

#[test]
fn a_card_at_main_rolling_out_says_so_with_the_in_progress_glyph() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![rolling_out("staging", 30, rollout(2, 4))]),
    ])
    .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.contains("◐ staging"), "{staging}");
    assert!(staging.ends_with(" rolling out 2/4"), "{staging}");
}

#[test]
fn a_card_behind_main_rolling_out_gives_its_gap_and_age_way() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![
            deployment("staging", 29, None),
            rolling_out("prod", 26, rollout(1, 3)),
        ]),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" rolling out 1/3"), "{prod}");
    assert!(!prod.contains('↓'), "{prod}");
}

#[test]
fn a_card_whose_rollout_is_done_goes_back_to_its_marker() {
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![rolling_out("staging", 30, rollout(4, 4))]),
    ])
    .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.contains("✓ staging"), "{staging}");
    assert!(staging.ends_with(" at main"), "{staging}");
}

#[test]
fn a_stalled_rollout_keeps_the_marker() {
    let mut stalled = rollout(1, 2);
    stalled.conditions.push(condition(
        "Progressing",
        "False",
        "ProgressDeadlineExceeded",
        "",
    ));
    let mut h = Harness::with_size(160, 20);

    h.run(vec![
        builds(main_builds()),
        deployed(vec![rolling_out("staging", 30, stalled)]),
    ])
    .unwrap();

    let staging = card_line(&h.screen(), "staging");
    assert!(staging.contains("✓ staging"), "{staging}");
    assert!(staging.ends_with(" at main"), "{staging}");
}

#[test]
fn a_narrow_card_rolling_out_keeps_only_the_counts() {
    let mut h = Harness::with_config(68, 20, narrow_columns());

    h.run(vec![
        builds(main_builds()),
        deployed(vec![
            deployment("staging", 29, None),
            rolling_out("prod", 26, rollout(1, 3)),
        ]),
    ])
    .unwrap();

    let prod = card_line(&h.screen(), "prod");
    assert!(prod.ends_with(" 1/3"), "{prod}");
    assert!(!prod.contains("rolling"), "{prod}");
}

#[test]
fn a_card_too_narrow_for_the_counts_keeps_its_name_whole() {
    let mut h = Harness::with_config(68, 20, narrow_columns());

    h.run(vec![
        builds(main_builds()),
        deployed(vec![rolling_out("eu-central", 26, rollout(1, 3))]),
    ])
    .unwrap();

    let card = card_line(&h.screen(), "eu-central");
    assert!(card.ends_with("◐ eu-central"), "{}", h.screen());
}

fn narrow_columns() -> Config {
    let mut config = Config::default();
    config.ui.min_column_width = 10;
    config
}

fn staging_then_prod() -> Vec<Deployment> {
    vec![
        deployment("staging", 29, None),
        deployment("prod", 26, None),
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

fn compares(h: &Harness) -> Vec<conveyor::app::CompareAsk> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::Compare(ask) => Some(ask.clone()),
            _ => None,
        })
        .collect()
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

fn focus_deployed() -> Vec<std::io::Result<conveyor::app::Input>> {
    vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
    ]
}

fn typed_filter(query: &str) -> Vec<std::io::Result<conveyor::app::Input>> {
    let mut keys = vec![key(KeyCode::Char('/'))];
    keys.extend(query.chars().map(|c| key(KeyCode::Char(c))));
    keys.push(key(KeyCode::Enter));
    keys
}

fn rolling_out(env: &str, sha_seed: u64, rollout: Rollout) -> Deployment {
    let mut row = deployment(env, sha_seed, None);
    row.rollout = Some(rollout);
    row
}

fn rollout(updated: u64, desired: u64) -> Rollout {
    Rollout {
        desired,
        updated,
        ready: desired,
        available: desired,
        ..Rollout::default()
    }
}
