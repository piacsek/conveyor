use std::io;

use conveyor::app::{Input, Request, StatusTarget};
use conveyor::config::Config;
use conveyor::model::prs::{PullRequest, StatusChange};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{footer, still_watching, tall, watchable};
use crate::support::{key, prs};

#[test]
fn starting_a_watch_turns_auto_merge_on_where_github_allows_it() {
    let mut h = tall();

    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    let sent = statuses(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].change, enable());
    assert!(footer(&h).contains("watching #4821"), "{}", footer(&h));
}

#[test]
fn starting_a_watch_with_auto_merge_already_on_sends_nothing() {
    let mut on = watchable(4821, "Retry hooks");
    on.auto_merge = true;
    on.can_disable_auto_merge = true;
    let mut h = tall();

    h.run(vec![
        prs(vec![on]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(statuses(&h).is_empty(), "{:?}", h.requests);
}

#[test]
fn the_watch_confirm_says_it_merges_once_the_checks_pass() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("It merges once its checks pass and reruns failing checks"),
        "{screen}"
    );
    assert!(screen.contains("│ up to 5 times."), "{screen}");
}

#[test]
fn with_no_retries_the_watch_confirm_says_nothing_is_rerun() {
    let mut config = Config::default();
    config.prs.watch_retries = 0;
    let mut h = conveyor_harness(config);

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(
        screen.contains("It merges once its checks pass; failing checks are not"),
        "{screen}"
    );
    assert!(screen.contains("│ rerun."), "{screen}");
}

#[test]
fn auto_merge_refused_at_the_start_ends_the_watch_with_its_own_mark() {
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    h.run(vec![status_answer(enable(), Err("auto-merge is off"))])
        .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: auto-merge could not be enabled"),
        "{}",
        footer(&h)
    );
    assert!(
        h.screen().contains("! enable auto-merge failed"),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn auto_merge_enabled_at_the_start_keeps_watching() {
    let mut h = tall();
    h.run(vec![
        prs(vec![auto_mergeable()]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    h.run(vec![status_answer(enable(), Ok(()))]).unwrap();

    assert!(still_watching(&mut h));
}

fn conveyor_harness(config: Config) -> crate::support::Harness {
    crate::support::Harness::with_config(160, 20, config)
}

fn auto_mergeable() -> PullRequest {
    let mut pull = watchable(4821, "Retry hooks");
    pull.node_id = "PR_kwDOAcme4821".to_string();
    pull.can_enable_auto_merge = true;
    pull
}

fn enable() -> StatusChange {
    StatusChange::EnableAutoMerge {
        node_id: "PR_kwDOAcme4821".to_string(),
        method: Config::default().merge_method("acme/webapp"),
        head_oid: "8c1f2a7d4821".to_string(),
    }
}

fn status_answer(change: StatusChange, result: Result<(), &str>) -> io::Result<Input> {
    Ok(Input::StatusChanged(
        StatusTarget {
            number: 4821,
            repo: "acme/webapp".to_string(),
            title: "Retry hooks".to_string(),
            head_oid: "8c1f2a7d4821".to_string(),
            change,
        },
        result.map_err(|err| err.to_string().into()),
    ))
}

fn statuses(h: &crate::support::Harness) -> Vec<StatusTarget> {
    h.requests
        .iter()
        .filter_map(|request| match request {
            Request::ChangeStatus(target) => Some(target.clone()),
            _ => None,
        })
        .collect()
}
