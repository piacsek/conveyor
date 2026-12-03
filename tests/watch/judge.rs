use conveyor::app::{Request, Stage};
use conveyor::config::Config;
use conveyor::model::prs::{
    Check, CheckConclusion, CheckState, MergeState, PrState, ReviewDecision,
};

use crate::helpers::{
    failing, failing_pr, footer, line_after, reruns, still_watching, tall, waiting_for_approval,
    watchable, watched,
};
use crate::support::{Harness, NOW, failed, prs, rerun_done, tick_at};

#[test]
fn a_watched_pull_request_whose_runs_failed_has_them_rerun_on_the_next_refresh() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing_pr(&[70])])]).unwrap();

    assert_eq!(h.requests.len(), 1);
    assert_eq!(
        h.requests[0],
        Request::Rerun {
            repo: "acme/webapp".to_string(),
            run_ids: vec![70],
        }
    );
    assert!(footer(&h).contains("rerunning #4821…"), "{}", footer(&h));
}

#[test]
fn a_rerun_of_several_runs_is_sent_once() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing_pr(&[70, 80])])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70, 80]);
}

#[test]
fn the_watch_waits_while_a_check_still_runs() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail.push(Check {
        name: "e2e".to_string(),
        conclusion: CheckConclusion::Pending,
        run_id: Some(80),
        ..Check::default()
    });
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn the_watch_sends_no_second_rerun_while_its_first_is_on_its_way() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn the_first_refresh_right_after_a_rerun_is_not_judged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        rerun_done(vec![(70, Ok(()))]),
        prs(vec![failing_pr(&[70])]),
        tick_at(NOW + 9),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);

    h.run(vec![tick_at(NOW + 10), prs(vec![failing_pr(&[70])])])
        .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], vec![70]);
    assert_eq!(sent[1], vec![70]);
}

#[test]
fn the_watch_ends_with_a_mark_once_its_reruns_are_used_up() {
    let mut config = Config::default();
    config.prs.watch_retries = 2;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        rerun_done(vec![(70, Ok(()))]),
        tick_at(NOW + 10),
        prs(vec![failing_pr(&[70])]),
        rerun_done(vec![(70, Ok(()))]),
        tick_at(NOW + 20),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], vec![70]);
    assert_eq!(sent[1], vec![70]);
    assert!(
        footer(&h).contains("stopped watching #4821: no retries left after 2 tries"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn no_retries_at_all_ends_the_watch_at_the_first_failure() {
    let mut config = Config::default();
    config.prs.watch_retries = 0;
    let mut h = Harness::with_config(160, 20, config);
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing_pr(&[70])])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: retries are off (prs.watch_retries = 0)"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_failing_check_with_no_run_to_rerun_ends_the_watch_with_a_mark() {
    let mut pull = watchable(4821, "Retry hooks");
    pull.checks = CheckState::Failure;
    pull.checks_detail = vec![Check {
        name: "ci/legacy".to_string(),
        conclusion: CheckConclusion::Failure,
        ..Check::default()
    }];
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: a failing check cannot be rerun"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
}

#[test]
fn all_green_keeps_watching() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![watchable(4821, "Retry hooks")])])
        .unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(still_watching(&mut h));
}

#[test]
fn new_commits_end_the_watch_without_a_mark() {
    let mut pushed = failing_pr(&[70]);
    pushed.head_oid = "f00dfeed".to_string();
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pushed])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: new commits were pushed"),
        "{}",
        footer(&h)
    );
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(!still_watching(&mut h));
}

#[test]
fn conflicts_end_the_watch_with_a_mark() {
    let mut dirty = failing_pr(&[70]);
    dirty.merge_state = MergeState::Dirty;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![dirty])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: has conflicts with its base"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
}

#[test]
fn requested_changes_end_the_watch_with_a_mark() {
    let mut blocked = failing_pr(&[70]);
    blocked.review = ReviewDecision::ChangesRequested;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![blocked])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: changes were requested"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_review_still_required_keeps_watching_and_rerunning() {
    let mut waiting = failing_pr(&[70]);
    waiting.review = ReviewDecision::ReviewRequired;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![waiting])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn a_merged_pull_request_ends_the_watch() {
    let mut merged = watchable(4821, "Retry hooks");
    merged.state = PrState::Merged;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![merged])]).unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it was merged"),
        "{}",
        footer(&h)
    );
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
}

#[test]
fn a_closed_pull_request_ends_the_watch() {
    let mut closed = failing_pr(&[70]);
    closed.state = PrState::Closed;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![closed])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: it was closed"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_pull_request_that_leaves_my_prs_ends_the_watch() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![watchable(4830, "Other")])]).unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it left My PRs"),
        "{}",
        footer(&h)
    );
    h.run(vec![prs(vec![watchable(4821, "Retry hooks")])])
        .unwrap();
    assert!(!still_watching(&mut h));
}

#[test]
fn a_failed_refresh_keeps_watching() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![failed(Stage::Prs, "gh: HTTP 502")]).unwrap();
    h.run(vec![prs(vec![watchable(4821, "Retry hooks")])])
        .unwrap();

    assert!(still_watching(&mut h));
}

#[test]
fn a_rerun_that_failed_ends_the_watch_and_keeps_its_own_mark() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        rerun_done(vec![(70, Err("HTTP 403"))]),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: its rerun failed"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! rerun failed: run 70: HTTP 403"),
        "{}",
        h.screen()
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn a_rerun_that_timed_out_keeps_watching() {
    use conveyor::app::Input;
    use conveyor::sources::failure::Failure;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        Ok(Input::Rerun(vec![(
            70,
            Err(Failure::unanswered("may be rerunning", 60)),
        )])),
        tick_at(NOW + 10),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], vec![70]);
    assert_eq!(sent[1], vec![70]);
}

#[test]
fn unwatching_while_its_rerun_is_on_its_way_sends_nothing_more() {
    use crate::support::key;
    use ratatui::crossterm::event::KeyCode;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        rerun_done(vec![(70, Ok(()))]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('w')),
        tick_at(NOW + 10),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn failing_runs_are_seen_on_a_card_that_is_not_selected() {
    let mut h = tall();
    let mut other = watchable(4830, "Other");
    other.checks = CheckState::Success;
    h.run(vec![prs(vec![
        watchable(4821, "Retry hooks"),
        other.clone(),
    ])])
    .unwrap();
    watched(&mut h, watchable(4821, "Retry hooks"));
    h.run(vec![crate::support::key(
        ratatui::crossterm::event::KeyCode::Char('j'),
    )])
    .unwrap();

    h.run(vec![prs(vec![failing_pr(&[70]), other])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("rerunning…"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_failing_unrerunnable_check_and_a_watched_one_failing_reruns_the_one_that_can() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail.push(failing("ci/legacy", 0));
    pull.checks_detail[1].run_id = None;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn a_failed_check_whose_run_has_not_concluded_yet_is_waited_for() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail[0].run_finished = false;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_failed_check_beside_a_job_waiting_for_an_approval_is_rerun() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail.push(waiting_for_approval("deploy", 80));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn only_the_finished_run_is_rerun_beside_one_held_by_an_approval() {
    let mut pull = failing_pr(&[70, 80]);
    pull.checks_detail[0].run_finished = false;
    pull.checks_detail[0].run_waits_for_approval = true;
    pull.checks_detail.push(waiting_for_approval("deploy", 70));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![80]);
}

#[test]
fn a_failure_held_only_by_an_approval_ends_the_watch_naming_it() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail[0].run_finished = false;
    pull.checks_detail[0].run_waits_for_approval = true;
    pull.checks_detail.push(waiting_for_approval("deploy", 70));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: deploy waits for an approval"),
        "{}",
        footer(&h)
    );
    assert!(
        line_after(&h.screen(), "#4821 Retry hooks").contains("! watch failed: "),
        "{}",
        h.screen()
    );
}

#[test]
fn a_newer_run_waiting_only_for_an_approval_does_not_hold_an_older_failure() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail[0].newer_run_running = true;
    pull.checks_detail.push(waiting_for_approval("deploy", 80));
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], vec![70]);
}

#[test]
fn a_failed_check_under_a_newer_run_still_running_is_waited_for() {
    let mut pull = failing_pr(&[70]);
    pull.checks_detail[0].newer_run_running = true;
    pull.checks_detail[0].newer_run_working = true;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![pull])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
    assert!(still_watching(&mut h));
}

#[test]
fn a_rerun_sent_by_hand_on_a_watched_pull_request_quiets_the_watch_too() {
    use crate::support::key;
    use ratatui::crossterm::event::KeyCode;
    let mut h = tall();
    watched(&mut h, failing_pr(&[70]));

    h.run(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('f')),
        rerun_done(vec![(70, Ok(()))]),
        prs(vec![failing_pr(&[70])]),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert!(still_watching(&mut h));
}

#[test]
fn unwatch_is_offered_while_the_watch_s_rerun_is_on_its_way() {
    use crate::support::key;
    use ratatui::crossterm::event::KeyCode;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![failing_pr(&[70])]), key(KeyCode::Char('S'))])
        .unwrap();

    assert!(h.screen().contains("w  unwatch"), "{}", h.screen());
    assert!(!h.screen().contains("m  merge"), "{}", h.screen());

    h.run(vec![key(KeyCode::Char('w'))]).unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821"),
        "{}",
        footer(&h)
    );
}

#[test]
fn other_letters_stay_refused_while_the_watch_s_rerun_is_on_its_way() {
    use crate::support::key;
    use ratatui::crossterm::event::KeyCode;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![failing_pr(&[70])]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('f')),
    ])
    .unwrap();

    let sent = reruns(&h);
    assert_eq!(sent.len(), 1);
    assert!(footer(&h).contains("nothing changed"), "{}", footer(&h));
}

#[test]
fn a_pull_request_turned_into_a_draft_ends_the_watch() {
    let mut draft = failing_pr(&[70]);
    draft.is_draft = true;
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs(vec![draft])]).unwrap();

    assert!(reruns(&h).is_empty(), "{:?}", h.requests);
    assert!(
        footer(&h).contains("stopped watching #4821: it is a draft"),
        "{}",
        footer(&h)
    );
    assert!(!h.screen().contains("watch failed"), "{}", h.screen());
}
