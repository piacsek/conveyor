use conveyor::app::Stage;
use conveyor::model::builds::BuildStatus;
use conveyor::model::deployed::Health;
use conveyor::model::prs::{Check, CheckConclusion, CheckState};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{nerd, three};
use crate::support::{
    Harness, NOW, build, builds, deployed, deployment, entry, fetching, job, jobs, key, pr, prs,
    queue, tick_at, tick_at_ms,
};

#[test]
fn shift_z_quiets_every_pull_request_card_to_its_title_line_and_back() {
    let mut h = Harness::new();

    h.run(vec![prs(three()), zen()]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✓ ↑ #1 a"), "{screen}");
    assert!(rows[2].starts_with("│  ✓ ↑ #2 b"), "{screen}");
    assert!(rows[3].starts_with("│  ✓ ↑ #3 c"), "{screen}");

    h.run(vec![zen()]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[2].starts_with("│▌   webapp"), "{screen}");
    assert!(rows[4].starts_with("│  ✓ ↑ #2 b"), "{screen}");
}

#[test]
fn in_zen_the_footer_shows_the_yin_yang_alone() {
    let mut h = Harness::new();

    h.run(vec![prs(three()), tick_at(NOW + 2), zen()]).unwrap();

    assert_eq!(footer(&h).trim_end(), "☯");
    assert_eq!(h.cell(0, 11).symbol(), "☯");
    assert_eq!(h.cell(1, 11).symbol(), " ");

    h.run(vec![zen()]).unwrap();

    assert!(
        footer(&h).starts_with("refreshed just now"),
        "{}",
        footer(&h)
    );
    assert!(
        footer(&h).trim_end().ends_with(&version()),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_failing_check_keeps_its_red_line_in_zen_and_a_pending_one_goes() {
    let mut h = Harness::new();
    let mut mixed = pr(1, "mixed");
    mixed.checks = CheckState::Failure;
    mixed.checks_detail = vec![
        check("build", CheckConclusion::Pending),
        check("lint", CheckConclusion::Failure),
        check("unit", CheckConclusion::Failure),
    ];
    let mut pending = pr(2, "pending");
    pending.checks = CheckState::Pending;
    pending.checks_detail = vec![check("build", CheckConclusion::Pending)];

    h.run(vec![prs(vec![mixed, pending, pr(3, "c")]), zen()])
        .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[1].starts_with("│▌ ✗ ↑ #1 mixed"), "{screen}");
    assert_eq!(first_column(rows[2]), "▌   ✗ lint ✗ unit");
    assert!(rows[3].starts_with("│  ● ↑ #2 pending"), "{screen}");
    assert!(rows[4].starts_with("│  ✓ ↑ #3 c"), "{screen}");
}

#[test]
fn a_hidden_failing_check_keeps_its_red_count_in_zen() {
    let mut h = Harness::new();
    let mut failing = pr(1, "failing");
    failing.checks = CheckState::Failure;
    failing.checks_detail = vec![
        check("build", CheckConclusion::Pending),
        check("lint", CheckConclusion::Failure),
        check("unit", CheckConclusion::Failure),
        check("e2e", CheckConclusion::Failure),
    ];

    h.run(vec![prs(vec![failing]), zen()]).unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert_eq!(first_column(rows[2]), "▌   ✗ lint ✗ unit +2");
}

#[test]
fn a_main_build_puts_its_title_on_its_first_line_and_keeps_only_a_failed_job_in_zen() {
    let mut h = Harness::new();

    h.run(vec![
        builds(vec![
            build(13, BuildStatus::Running, Some((13, "ana", "add the cache"))),
            build(12, BuildStatus::Failure, Some((12, "bo", "fix the parser"))),
            build(11, BuildStatus::Success, None),
        ]),
        jobs(1013, vec![job(2, "Lint", BuildStatus::Running, None)]),
        jobs(
            1012,
            vec![job(1, "Core", BuildStatus::Failure, Some("Dependencies"))],
        ),
        zen(),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(
        column(rows[1], 2).starts_with("  ● #13 add the cache"),
        "{screen}"
    );
    assert!(
        column(rows[2], 2).starts_with("  ✗ #12 fix the parser"),
        "{screen}"
    );
    assert_eq!(column(rows[3], 2), "    ✗ Core · Dependencies");
    assert!(column(rows[4], 2).starts_with("  ✓ run 11 "), "{screen}");
    assert_eq!(column(rows[5], 2), "");
}

#[test]
fn a_queue_card_keeps_its_title_and_its_failed_job_in_zen() {
    let mut h = Harness::new();
    let mut fine = entry(1, 21, "ana", "queued fine");
    fine.run = Some(build(31, BuildStatus::Running, None));
    let mut broken = entry(2, 22, "bo", "queued broken");
    broken.run = Some(build(32, BuildStatus::Failure, None));

    h.run(vec![
        queue(vec![fine, broken]),
        jobs(
            1032,
            vec![job(3, "Core", BuildStatus::Failure, Some("Migrate"))],
        ),
        zen(),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(
        column(rows[1], 1).starts_with("  ● #21 queued fine"),
        "{screen}"
    );
    assert!(
        column(rows[2], 1).starts_with("  ✗ #22 queued broken"),
        "{screen}"
    );
    assert_eq!(column(rows[3], 1), "    ✗ Core · Migrate");
    assert_eq!(column(rows[4], 1), "");
}

#[test]
fn a_deployed_card_keeps_its_name_and_marker_line_and_its_red_lines_in_zen() {
    let mut h = Harness::new();
    let mut prod = deployment("prod", 24, Some((4790, "dave", "Spike tests")));
    prod.health = Health::Alert("CrashLoopBackOff".to_string());
    let mut uat = deployment("uat", 0, None);
    uat.sha = None;
    uat.error = Some("ERROR: Active profile expired.".to_string().into());

    h.run(vec![
        deployed(vec![
            deployment("staging", 26, Some((4840, "bob", "Speed up CI"))),
            prod,
            uat,
        ]),
        zen(),
    ])
    .unwrap();

    let screen = h.screen();
    let rows: Vec<&str> = screen.lines().collect();
    assert_eq!(column(rows[1], 3), "  ○ staging");
    assert_eq!(column(rows[2], 3), "  ○ ‼ prod");
    assert_eq!(column(rows[3], 3), "    CrashLoopBackOff");
    assert_eq!(column(rows[4], 3), "  ✗ uat");
    assert_eq!(column(rows[5], 3), "    ERROR: Active profile expired.");
    assert_eq!(column(rows[6], 3), "");
}

#[test]
fn no_spinner_turns_between_two_draws_in_zen_while_a_refresh_and_a_write_run() {
    let mut h = Harness::new();
    let mut draft = pr(1, "a");
    draft.is_draft = true;

    h.run(vec![
        prs(vec![draft]),
        fetching(Stage::Prs),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
        zen(),
        tick_at_ms(NOW * 1000),
    ])
    .unwrap();
    let before = h.screen();
    h.run(vec![tick_at_ms(NOW * 1000 + 100)]).unwrap();

    assert_eq!(h.screen(), before);
    assert!(before.contains("│▌ ⠋ ≈ #1 a"), "{before}");
}

#[test]
fn in_zen_a_notice_or_the_filter_follows_the_yin_yang() {
    let mut h = Harness::new();

    h.run(vec![
        prs(vec![pr(1, "alpha"), pr(2, "zulu"), pr(3, "kilo")]),
        zen(),
        key(KeyCode::Char('/')),
        key(KeyCode::Char('z')),
        key(KeyCode::Char('u')),
        key(KeyCode::Enter),
    ])
    .unwrap();

    assert_eq!(footer(&h).trim_end(), "☯ /zu  1/3");

    h.run(vec![key(KeyCode::Char('y'))]).unwrap();

    assert_eq!(footer(&h).trim_end(), "☯ copied #2");
}

#[test]
fn in_zen_with_nerd_icons_the_demo_marker_stays_and_the_logo_goes() {
    use ratatui::style::Color;
    let mut h = Harness::with_config(160, 12, nerd());
    h.app.demo = true;

    h.run(vec![prs(three()), zen()]).unwrap();

    let footer = footer(&h);
    assert!(footer.starts_with("☯ "), "{footer:?}");
    assert!(footer.ends_with(" demo"), "{footer:?}");
    assert!(!footer.contains('\u{f01a8}'), "{footer:?}");
    assert!(!footer.contains("conveyor"), "{footer:?}");
    assert_eq!(h.cell(0, 11).symbol(), "☯");
    assert_eq!(h.cell(1, 11).symbol(), " ");
    assert_eq!(h.cell(156, 11).fg, Color::Magenta);
}

fn zen() -> std::io::Result<conveyor::app::Input> {
    key(KeyCode::Char('Z'))
}

fn footer(h: &Harness) -> String {
    h.screen().lines().last().unwrap().to_string()
}

fn version() -> String {
    format!("conveyor v{}", env!("CARGO_PKG_VERSION"))
}

fn check(name: &str, conclusion: CheckConclusion) -> Check {
    Check {
        name: name.to_string(),
        conclusion,
        ..Check::default()
    }
}

fn first_column(row: &str) -> &str {
    column(row, 0)
}

fn column(row: &str, index: usize) -> &str {
    row.split('│')
        .nth(2 * index + 1)
        .unwrap_or_default()
        .trim_end()
}
