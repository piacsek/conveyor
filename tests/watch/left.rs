use conveyor::app::{Input, Request, pull_key};
use conveyor::model::prs::PrState;
use conveyor::sources::failure::Failure;

use crate::helpers::{footer, still_watching, tall, watchable, watched};
use crate::support::{prs, prs_paged, prs_partly};

#[test]
fn a_watched_pull_request_that_leaves_its_tab_has_its_state_read_once() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        prs(vec![watchable(4830, "Other")]),
    ])
    .unwrap();

    let asked: Vec<&Request> = h
        .requests
        .iter()
        .filter(|request| matches!(request, Request::PrState { .. }))
        .collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0],
        &Request::PrState {
            repo: "acme/webapp".to_string(),
            number: 4821,
        }
    );
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_watched_pull_request_that_left_its_tab_merged_ends_as_merged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        state(Ok(PrState::Merged)),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
    assert!(!h.screen().contains("failed"), "{}", h.screen());
    assert!(!still_watching(&mut h));
}

#[test]
fn a_watched_pull_request_that_left_its_tab_closed_ends_as_left() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        state(Ok(PrState::Closed)),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it left My PRs"),
        "{}",
        footer(&h)
    );
    assert!(!still_watching(&mut h));
}

#[test]
fn a_failed_state_read_is_asked_again_on_the_next_result() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        state(Err("gh: HTTP 502".to_string().into())),
        prs(vec![watchable(4830, "Other")]),
    ])
    .unwrap();

    assert_eq!(asked(&h), 2);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_second_failed_state_read_ends_the_watch_as_left() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        state(Err("gh: HTTP 502".to_string().into())),
        prs(vec![watchable(4830, "Other")]),
        state(Err("gh: HTTP 502".to_string().into())),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it left My PRs"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_failed_state_read_is_forgotten_once_the_pull_request_comes_back() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs(vec![watchable(4830, "Other")]),
        state(Err("gh: HTTP 502".to_string().into())),
        prs(vec![watchable(4821, "Retry hooks")]),
        prs(vec![watchable(4830, "Other")]),
        state(Err("gh: HTTP 502".to_string().into())),
        prs(vec![watchable(4830, "Other")]),
    ])
    .unwrap();

    assert_eq!(asked(&h), 3);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_watched_pull_request_missing_from_the_loaded_pages_reads_its_state_first() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![prs_paged(0, vec![watchable(4830, "Other")], 46, 1)])
        .unwrap();

    assert_eq!(asked(&h), 1);
    assert!(
        !h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn a_watch_that_left_merged_ends_without_loading_pages() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Merged)),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
    assert!(
        !h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn an_open_watch_missing_from_the_loaded_pages_asks_for_the_next_page() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Open)),
    ])
    .unwrap();

    assert!(
        h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_watch_reads_again_on_the_next_result_and_asks_for_one_page_while_it_loads() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Open)),
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Open)),
    ])
    .unwrap();

    assert_eq!(asked(&h), 2);
    let more = h
        .requests
        .iter()
        .filter(|request| **request == Request::MorePrs(0))
        .count();
    assert_eq!(more, 1);
}

#[test]
fn a_watch_found_on_a_later_page_keeps_watching_and_the_selection_stays() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Open)),
        prs_paged(
            0,
            vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")],
            46,
            2,
        ),
    ])
    .unwrap();

    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
    assert_eq!(h.app.prs.column().selected().unwrap().number, 4830);
    h.run(vec![prs(vec![watchable(4821, "Retry hooks")])])
        .unwrap();
    assert!(still_watching(&mut h));
}

#[test]
fn a_watch_missing_from_every_page_ends_as_left() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let rest = || vec![watchable(4830, "Other"), watchable(4831, "More")];

    h.run(vec![
        prs_paged(0, vec![watchable(4830, "Other")], 46, 1),
        state(Ok(PrState::Open)),
        prs_paged(0, rest(), 2, 2),
    ])
    .unwrap();
    assert_eq!(asked(&h), 1);

    h.run(vec![prs_paged(0, rest(), 2, 2), state(Ok(PrState::Open))])
        .unwrap();

    assert_eq!(asked(&h), 2);
    assert!(
        footer(&h).contains("stopped watching #4821: it left My PRs"),
        "{}",
        footer(&h)
    );
}

#[test]
fn a_watch_on_a_tab_of_several_pages_reads_only_once_its_row_is_missing_twice_in_a_row() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let rest = || vec![watchable(4830, "Other"), watchable(4831, "More")];
    let back = vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")];

    h.run(vec![
        prs_paged(0, rest(), 2, 2),
        prs_paged(0, back, 2, 2),
        prs_paged(0, rest(), 2, 2),
    ])
    .unwrap();

    assert_eq!(asked(&h), 0);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn a_watch_on_a_refresh_whose_later_page_failed_reads_its_state_and_ends_when_merged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let partly = || prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504");

    h.run(vec![partly(), state(Ok(PrState::Merged))]).unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
    assert!(
        !h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn a_watch_on_a_row_kept_from_a_page_that_failed_still_ends_when_merged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let both = vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")];
    let partly = || prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504");

    h.run(vec![
        prs_paged(0, both, 46, 2),
        partly(),
        partly(),
        state(Ok(PrState::Merged)),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
}

#[test]
fn a_watch_on_a_row_pushed_onto_a_page_that_failed_still_ends_when_merged() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let loaded = vec![
        watchable(4830, "Other"),
        watchable(4821, "Retry hooks"),
        watchable(4831, "Third"),
        watchable(4832, "Fourth"),
    ];
    let pushed = vec![watchable(4833, "New"), watchable(4830, "Other")];
    let partly = || prs_partly(0, pushed.clone(), 46, 1, "gh: HTTP 504");

    h.run(vec![
        prs_paged(0, loaded, 46, 2),
        partly(),
        partly(),
        state(Ok(PrState::Merged)),
    ])
    .unwrap();

    assert!(footer(&h).starts_with("#4821 merged "), "{}", footer(&h));
}

#[test]
fn a_watch_on_a_refresh_whose_later_page_failed_asks_for_no_page_while_open() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));

    h.run(vec![
        prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504"),
        state(Ok(PrState::Open)),
    ])
    .unwrap();

    assert_eq!(asked(&h), 1);
    assert!(
        !h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

#[test]
fn an_open_watch_whose_page_keeps_failing_ends_after_the_second_failed_walk_saying_so() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let clean = || prs_paged(0, vec![watchable(4830, "Other")], 46, 1);
    let partly = || prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504");

    h.run(vec![
        clean(),
        state(Ok(PrState::Open)),
        partly(),
        state(Ok(PrState::Open)),
        clean(),
        state(Ok(PrState::Open)),
        partly(),
        state(Ok(PrState::Open)),
        clean(),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: its page of My PRs keeps failing"),
        "{}",
        footer(&h)
    );
    let more = h
        .requests
        .iter()
        .filter(|request| **request == Request::MorePrs(0))
        .count();
    assert_eq!(more, 2);
}

#[test]
fn an_open_watch_on_a_row_kept_from_a_page_that_keeps_failing_keeps_watching() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let both = vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")];
    let partly = || prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504");

    h.run(vec![
        prs_paged(0, both, 46, 2),
        partly(),
        state(Ok(PrState::Open)),
        partly(),
        state(Ok(PrState::Open)),
        partly(),
        state(Ok(PrState::Open)),
        partly(),
        state(Ok(PrState::Open)),
    ])
    .unwrap();

    assert_eq!(asked(&h), 4);
    assert!(
        !h.requests.contains(&Request::MorePrs(0)),
        "{:?}",
        h.requests
    );
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
    assert!(h.app.watching(pull_key("acme/webapp", 4821)));
}

#[test]
fn a_watch_on_a_kept_row_reads_its_state_on_the_first_result_that_keeps_it() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let both = vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")];

    h.run(vec![
        prs_paged(0, both, 46, 2),
        prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504"),
        state(Ok(PrState::Closed)),
    ])
    .unwrap();

    assert!(
        footer(&h).contains("stopped watching #4821: it left My PRs"),
        "{}",
        footer(&h)
    );
}

#[test]
fn failed_state_reads_on_a_kept_row_do_not_end_the_watch() {
    let mut h = tall();
    watched(&mut h, watchable(4821, "Retry hooks"));
    let both = vec![watchable(4830, "Other"), watchable(4821, "Retry hooks")];
    let partly = || prs_partly(0, vec![watchable(4830, "Other")], 46, 1, "gh: HTTP 504");
    let failed = || state(Err("gh: HTTP 502".to_string().into()));

    h.run(vec![
        prs_paged(0, both, 46, 2),
        partly(),
        failed(),
        partly(),
        failed(),
        partly(),
        failed(),
    ])
    .unwrap();

    assert_eq!(asked(&h), 3);
    assert!(!footer(&h).contains("stopped watching"), "{}", footer(&h));
}

fn asked(h: &crate::support::Harness) -> usize {
    h.requests
        .iter()
        .filter(|request| matches!(request, Request::PrState { .. }))
        .count()
}

fn state(result: Result<PrState, Failure>) -> std::io::Result<Input> {
    Ok(Input::PrState {
        repo: "acme/webapp".to_string(),
        number: 4821,
        result,
    })
}
