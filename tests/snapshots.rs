mod support;

use conveyor::app::Stage;
use conveyor::model::prs::{
    Check, CheckConclusion, CheckState, MergeState, PullRequest, ReviewDecision,
};
use ratatui::crossterm::event::KeyCode;
use support::{
    Harness, build, builds, entry, failed, job, jobs, key, pr, prs, queue, status_target,
};

fn sample() -> Vec<PullRequest> {
    let mut failing = pr(4821, "Retry webhook delivery with backoff");
    failing.checks = CheckState::Failure;
    failing.head_ref = "webhook-retry-backoff".to_string();
    failing.base_ref = "main".to_string();
    failing.additions = 12;
    failing.deletions = 3;
    failing.review = ReviewDecision::Approved;
    failing.merge_state = MergeState::Blocked;
    failing.checks_detail = vec![
        Check {
            name: "lint".to_string(),
            conclusion: CheckConclusion::Success,
            url: "https://github.com/acme/webapp/actions/runs/1/job/2".to_string(),
            ..Default::default()
        },
        Check {
            name: "api / test".to_string(),
            conclusion: CheckConclusion::Failure,
            url: "https://github.com/acme/webapp/actions/runs/1/job/3".to_string(),
            ..Default::default()
        },
    ];
    let mut pending = pr(4830, "Add rate limit headers to the API");
    pending.checks = CheckState::Pending;
    pending.repo = "acme/auth".to_string();
    let mut draft = pr(4790, "Spike: parallel test runner");
    draft.is_draft = true;
    draft.checks = CheckState::None;
    vec![failing, pending, draft]
}

fn queue_sample() -> Vec<conveyor::model::queue::QueueEntry> {
    let mut first = entry(1, 4821, "alice", "Retry webhook delivery with backoff");
    first.state = conveyor::model::queue::QueueState::AwaitingChecks;
    first.checks = CheckState::Pending;
    first.eta = Some(std::time::Duration::from_secs(12 * 60));
    let mut run = build(312, conveyor::model::builds::BuildStatus::Running, None);
    run.id = 4242;
    run.actor = "github-merge-queue[bot]".to_string();
    first.run = Some(run);
    let mut second = entry(2, 4830, "carol", "Add rate limit headers to the API");
    second.jump = true;
    vec![first, second]
}

#[test]
fn prs_tabs_layout() {
    let mut config = conveyor::config::Config::default();
    config.prs.tab = ["mine", "review", "team"]
        .map(|name| conveyor::config::PrsTab {
            name: name.to_string(),
            query: format!("is:pr {name}"),
            limit: None,
        })
        .to_vec();
    let mut h = Harness::with_config(160, 12, config);
    h.run(vec![
        prs(sample()),
        key(KeyCode::Tab),
        support::prs_in(1, sample().into_iter().skip(1).collect()),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn queue_tabs_layout() {
    let mut h = Harness::with_config(160, 12, two_repos());
    h.run(vec![
        support::queue_in(0, "acme/monorepo", queue_sample()),
        key(KeyCode::Char('l')),
        key(KeyCode::Tab),
        support::queue_in(
            1,
            "acme/infra",
            queue_sample().into_iter().skip(1).collect(),
        ),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn queue_tabs_narrow_layout() {
    let mut h = Harness::with_config(80, 12, two_repos());
    h.run(vec![
        support::queue_in(0, "acme/monorepo", queue_sample()),
        key(KeyCode::Char('l')),
        key(KeyCode::Tab),
        support::queue_in(
            1,
            "acme/infra",
            queue_sample().into_iter().skip(1).collect(),
        ),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn list_layout() {
    let mut h = Harness::new();
    h.run(vec![
        prs(sample()),
        queue(queue_sample()),
        key(KeyCode::Char('j')),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn builds_layout() {
    let mut h = Harness::with_size(160, 20);
    let mut running = build(
        312,
        conveyor::model::builds::BuildStatus::Running,
        Some((4840, "bob", "Speed up CI with a warm cache")),
    );
    running.finished_at = None;
    let failed = build(
        311,
        conveyor::model::builds::BuildStatus::Failure,
        Some((
            4821,
            "alice",
            "[AIE-65] Retry webhook delivery with backoff and a jitter window",
        )),
    );
    let cancelled = build(
        310,
        conveyor::model::builds::BuildStatus::Cancelled,
        Some((4830, "carol", "Add rate limit headers to the API")),
    );

    h.run(vec![
        builds(vec![running, failed, cancelled]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        jobs(
            1311,
            vec![job(
                1,
                "Nx / Status",
                conveyor::model::builds::BuildStatus::Failure,
                Some("Check Nx workflow status"),
            )],
        ),
        jobs(
            1310,
            vec![job(
                2,
                "Nx / Status",
                conveyor::model::builds::BuildStatus::Failure,
                Some("Check Nx workflow status"),
            )],
        ),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn queue_details_layout() {
    let mut h = Harness::with_size(160, 20);
    h.run(vec![
        prs(sample()),
        queue(queue_sample()),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('d')),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn filter_layout() {
    let mut h = Harness::new();
    h.run(vec![
        prs(sample()),
        key(KeyCode::Char('/')),
        key(KeyCode::Char('r')),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn details_layout() {
    let mut h = Harness::with_size(160, 20);
    h.run(vec![prs(sample()), key(KeyCode::Char('d'))]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn error_layout() {
    let mut h = Harness::new();
    h.run(vec![
        prs(sample()),
        failed(Stage::Prs, "gh: HTTP 401: Bad credentials"),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn empty_layout() {
    let mut h = Harness::new();
    h.run(vec![prs(vec![])]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn loading_layout() {
    let mut h = Harness::new();
    h.run(vec![]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn tabs_layout() {
    let mut h = Harness::with_size(80, 12);
    h.run(vec![prs(sample())]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn help_layout() {
    let mut h = Harness::with_size(160, 24);
    h.run(vec![prs(sample()), key(KeyCode::Char('?'))]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn zoom_layout() {
    let mut h = Harness::new();
    h.run(vec![prs(sample()), key(KeyCode::Char('z'))]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn confirm_layout() {
    let mut h = Harness::with_size(80, 16);
    h.run(vec![
        prs(sample()),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('m')),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn manage_layout() {
    let mut h = Harness::with_size(80, 16);
    h.run(vec![prs(sample()), key(KeyCode::Char('S'))]).unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn failed_card_layout() {
    let mut h = Harness::with_size(160, 16);
    h.run(vec![
        prs(sample()),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
        Ok(conveyor::app::Input::StatusChanged(
            status_target(4821, "", conveyor::model::prs::StatusChange::Draft),
            Err("GraphQL: Pull request is in the merge queue"
                .to_string()
                .into()),
        )),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('t')),
    ])
    .unwrap();
    insta::assert_snapshot!(versionless(h.screen()));
}

#[test]
fn no_snapshot_carries_the_crate_version() {
    let versioned = format!("conveyor v{}", env!("CARGO_PKG_VERSION"));
    assert_eq!(snapshots_holding(&versioned), "");
}

fn versionless(screen: String) -> String {
    let logo = conveyor::ui::logo(conveyor::config::Icons::Plain).to_string();
    let placeholder = logo.replace(env!("CARGO_PKG_VERSION"), "X.Y.Z");
    screen
        .lines()
        .map(|line| match line.strip_suffix(&logo) {
            Some(left) => {
                let width = line.chars().count() - placeholder.chars().count();
                format!("{:<width$}{placeholder}", left.trim_end())
            }
            None => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn snapshots_holding(text: &str) -> String {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots");
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|file| file.unwrap())
        .filter(|file| std::fs::read_to_string(file.path()).unwrap().contains(text))
        .map(|file| file.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.join(" ")
}

fn two_repos() -> conveyor::config::Config {
    conveyor::config::Config {
        repo: ["acme/monorepo", "acme/infra"]
            .map(|name| conveyor::config::Repo {
                name: name.to_string(),
                ..conveyor::config::Repo::default()
            })
            .to_vec(),
        ..conveyor::config::Config::default()
    }
}
