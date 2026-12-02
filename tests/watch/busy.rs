use conveyor::app::Request;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{failing_pr, footer, reruns, tall, watched};
use crate::support::{key, prs};

#[test]
fn a_letter_picked_while_the_watch_s_rerun_runs_on_that_row_is_refused() {
    let mut h = tall();
    watched(&mut h, failing_pr(&[70]));

    h.run(vec![key(KeyCode::Char('S'))]).unwrap();
    let popup = h.app.mode.clone();
    h.run(vec![key(KeyCode::Esc), prs(vec![failing_pr(&[70])])])
        .unwrap();
    h.app.mode = popup;
    h.run(vec![key(KeyCode::Char('f'))]).unwrap();

    assert_eq!(reruns(&h).len(), 1);
    assert!(footer(&h).contains("rerunning #4821…"), "{}", footer(&h));
}

#[test]
fn a_confirm_answered_while_the_watch_s_rerun_runs_on_that_row_is_refused() {
    let mut h = tall();
    watched(&mut h, failing_pr(&[70]));

    h.run(vec![key(KeyCode::Char('S')), key(KeyCode::Char('m'))])
        .unwrap();
    let dialog = h.app.mode.clone();
    h.run(vec![key(KeyCode::Esc), prs(vec![failing_pr(&[70])])])
        .unwrap();
    h.app.mode = dialog;
    h.run(vec![key(KeyCode::Char('y'))]).unwrap();

    assert!(
        !h.requests
            .iter()
            .any(|request| matches!(request, Request::Merge(_))),
        "{:?}",
        h.requests
    );
    assert!(footer(&h).contains("rerunning #4821…"), "{}", footer(&h));
}

#[test]
fn the_watch_does_not_rerun_while_the_popup_is_open_on_its_row() {
    let mut h = tall();
    watched(&mut h, failing_pr(&[70]));

    h.run(vec![key(KeyCode::Char('S')), prs(vec![failing_pr(&[70])])])
        .unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);

    h.run(vec![key(KeyCode::Esc), prs(vec![failing_pr(&[70])])])
        .unwrap();

    assert_eq!(reruns(&h).len(), 1);
}

#[test]
fn the_watch_does_not_rerun_while_a_confirm_dialog_is_open_on_its_row() {
    let mut h = tall();
    watched(&mut h, failing_pr(&[70]));

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('m')),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
}
