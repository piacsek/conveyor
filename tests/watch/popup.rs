use conveyor::app::{Request, Stage};
use conveyor::model::prs::PrState;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{footer, tall, watchable};
use crate::support::{key, prs};

#[test]
fn the_popup_offers_to_watch_an_open_pull_request() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(h.screen().contains("w  watch"), "{}", h.screen());
}

#[test]
fn watching_a_draft_is_refused_in_the_popup() {
    let mut draft = watchable(4821, "Retry hooks");
    draft.is_draft = true;
    let mut h = tall();

    h.run(vec![prs(vec![draft]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen().contains("w  watch · #4821 is a draft"),
        "{}",
        h.screen()
    );
}

#[test]
fn watching_a_queued_pull_request_is_refused_in_the_popup() {
    let mut queued = watchable(4821, "Retry hooks");
    queued.queue_position = Some(2);
    let mut h = tall();

    h.run(vec![prs(vec![queued]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen()
            .contains("w  watch · #4821 is in the merge queue"),
        "{}",
        h.screen()
    );
}

#[test]
fn watching_a_merged_pull_request_is_refused_in_the_popup() {
    let mut merged = watchable(4821, "Retry hooks");
    merged.state = PrState::Merged;
    let mut h = tall();

    h.run(vec![prs(vec![merged]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen().contains("w  watch · #4821 is merged"),
        "{}",
        h.screen()
    );
}

#[test]
fn watching_a_closed_pull_request_is_refused_in_the_popup() {
    let mut closed = watchable(4821, "Retry hooks");
    closed.state = PrState::Closed;
    let mut h = tall();

    h.run(vec![prs(vec![closed]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen().contains("w  watch · #4821 is closed"),
        "{}",
        h.screen()
    );
}

#[test]
fn w_asks_before_watching() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
    ])
    .unwrap();

    assert!(
        h.screen().contains("watch #4821 Retry hooks?"),
        "{}",
        h.screen()
    );
    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn y_starts_the_watch_and_refreshes_its_tab() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(footer(&h).contains("watching #4821"), "{}", footer(&h));
    assert_eq!(h.requests.len(), 1);
    assert_eq!(h.requests[0], Request::Refresh(Stage::Prs, 0));
}

#[test]
fn any_other_key_than_y_watches_nothing() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('n')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(h.screen().contains("w  watch"), "{}", h.screen());
    assert!(!h.screen().contains("unwatch"), "{}", h.screen());
    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn y_refuses_when_the_pull_request_got_new_commits_meanwhile() {
    let mut pushed = watchable(4821, "Retry hooks");
    pushed.head_oid = "f00dfeed".to_string();
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        prs(vec![pushed]),
        key(KeyCode::Char('y')),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("the pull request changed; press S again"),
        "{}",
        footer(&h)
    );
    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn a_watched_pull_request_offers_unwatch_which_acts_on_the_letter() {
    let mut h = tall();

    h.run(vec![
        prs(vec![watchable(4821, "Retry hooks")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        key(KeyCode::Char('y')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(h.screen().contains("w  unwatch"), "{}", h.screen());

    h.run(vec![key(KeyCode::Char('w'))]).unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821"),
        "{}",
        footer(&h)
    );

    h.run(vec![key(KeyCode::Char('S'))]).unwrap();

    assert!(!h.screen().contains("unwatch"), "{}", h.screen());
}

#[test]
fn watching_a_pull_request_with_conflicts_is_refused_in_the_popup() {
    let mut dirty = watchable(4821, "Retry hooks");
    dirty.merge_state = conveyor::model::prs::MergeState::Dirty;
    let mut h = tall();

    h.run(vec![prs(vec![dirty]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen()
            .contains("w  watch · #4821 has conflicts with its base"),
        "{}",
        h.screen()
    );
}

#[test]
fn watching_a_pull_request_with_changes_requested_is_refused_in_the_popup() {
    let mut blocked = watchable(4821, "Retry hooks");
    blocked.review = conveyor::model::prs::ReviewDecision::ChangesRequested;
    let mut h = tall();

    h.run(vec![prs(vec![blocked]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(
        h.screen()
            .contains("w  watch · changes were requested on #4821"),
        "{}",
        h.screen()
    );
}
