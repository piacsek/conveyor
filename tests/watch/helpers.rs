use conveyor::model::prs::{Check, CheckConclusion, PullRequest};

use crate::support::{Harness, pr};

pub fn tall() -> Harness {
    Harness::with_size(160, 20)
}

pub fn watchable(number: u64, title: &str) -> PullRequest {
    let mut pull = pr(number, title);
    pull.head_oid = format!("8c1f2a7d{number}");
    pull
}

pub fn failing(name: &str, run_id: u64) -> Check {
    Check {
        name: name.to_string(),
        conclusion: CheckConclusion::Failure,
        run_id: Some(run_id),
        run_finished: true,
        ..Check::default()
    }
}

pub fn footer(h: &Harness) -> String {
    h.screen().lines().last().unwrap_or_default().to_string()
}

pub fn watched(h: &mut Harness, pull: PullRequest) {
    use crate::support::{key, prs};
    use ratatui::crossterm::event::KeyCode;
    h.run(vec![
        prs(vec![pull]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();
    h.requests.clear();
}

pub fn failing_pr(runs: &[u64]) -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.checks = conveyor::model::prs::CheckState::Failure;
    pull.checks_detail = runs
        .iter()
        .map(|run| failing(&format!("test {run}"), *run))
        .collect();
    pull
}

pub fn reruns(h: &Harness) -> Vec<Vec<u64>> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            conveyor::app::Request::Rerun { run_ids, .. } => Some(run_ids.clone()),
            _ => None,
        })
        .collect()
}

pub fn line_after(screen: &str, needle: &str) -> String {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle} is not on screen: {screen}"));
    lines[at + 1].to_string()
}

pub fn still_watching(h: &mut Harness) -> bool {
    use crate::support::key;
    use ratatui::crossterm::event::KeyCode;
    h.run(vec![key(KeyCode::Char('S'))]).unwrap();
    let watching = h.screen().contains("w  unwatch");
    h.run(vec![key(KeyCode::Esc)]).unwrap();
    watching
}

pub fn fetched_once(h: &Harness) -> Vec<usize> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            conveyor::app::Request::RefreshOnce(conveyor::app::Stage::Prs, tab) => Some(*tab),
            _ => None,
        })
        .collect()
}

pub fn two_tabs(background: bool) -> conveyor::config::Config {
    let mut config = conveyor::config::Config::default();
    config.prs.background_tabs = background;
    config.prs.tab = ["mine", "review"]
        .into_iter()
        .map(|name| conveyor::config::PrsTab {
            name: name.to_string(),
            query: format!("is:pr {name}"),
            limit: None,
        })
        .collect();
    config
}

pub fn status_answer(
    change: conveyor::model::prs::StatusChange,
    result: Result<(), &str>,
) -> std::io::Result<conveyor::app::Input> {
    Ok(conveyor::app::Input::StatusChanged(
        conveyor::app::StatusTarget {
            number: 4821,
            repo: "acme/webapp".to_string(),
            title: "Retry hooks".to_string(),
            head_oid: "8c1f2a7d4821".to_string(),
            change,
        },
        result.map_err(|err| err.to_string().into()),
    ))
}

pub fn statuses(h: &crate::support::Harness) -> Vec<conveyor::app::StatusTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            conveyor::app::Request::ChangeStatus(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}

pub fn queued() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.merge_state = conveyor::model::prs::MergeState::Clean;
    pull.merge_queue_enabled = true;
    pull.queue_position = Some(1);
    pull
}

pub fn left(kind: conveyor::model::health::EventKind, at: u64) -> PullRequest {
    let mut pull = queued();
    pull.queue_position = None;
    pull.queue_event = Some(conveyor::model::health::Event {
        at: std::time::UNIX_EPOCH + std::time::Duration::from_secs(at),
        kind,
    });
    pull
}

pub fn enqueue() -> conveyor::model::prs::StatusChange {
    conveyor::model::prs::StatusChange::Enqueue {
        node_id: "PR_kwDOAcme4821".to_string(),
        head_oid: "8c1f2a7d4821".to_string(),
        jump: false,
    }
}
