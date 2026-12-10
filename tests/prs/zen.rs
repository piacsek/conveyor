use conveyor::model::prs::{Check, CheckConclusion, CheckState};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::three;
use crate::support::{Harness, NOW, key, pr, prs, tick_at};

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
    row.split('│').nth(1).unwrap_or_default().trim_end()
}
