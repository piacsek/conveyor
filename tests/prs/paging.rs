use conveyor::app::{Input, Request, Stage};
use conveyor::config::{Config, PrsTab};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{highlighted_row, three};
use crate::support::{Harness, checkout_target, failed, key, pr, prs_in, prs_paged, prs_partly};

#[test]
fn the_title_counts_every_pull_request_the_search_matches() {
    let mut h = Harness::new();

    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    assert!(h.screen().contains("PRs (46)"), "{}", h.screen());
}

#[test]
fn with_a_filter_on_the_title_counts_the_loaded_rows() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![
        key(KeyCode::Char('/')),
        key(KeyCode::Char('#')),
        key(KeyCode::Char('2')),
        key(KeyCode::Enter),
    ])
    .unwrap();

    assert!(h.screen().contains("PRs (1/3)"), "{}", h.screen());
}

#[test]
fn a_search_with_no_results_reads_zero() {
    let mut h = Harness::new();

    h.run(vec![prs_paged(0, Vec::new(), 0, 1)]).unwrap();

    assert!(h.screen().contains("PRs (0)"), "{}", h.screen());
    assert!(h.screen().contains("no open pull requests"));
}

#[test]
fn moving_onto_the_last_loaded_row_asks_for_one_more_page() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![key(KeyCode::Char('j')), key(KeyCode::Char('j'))])
        .unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn g_onto_the_last_loaded_row_asks_for_one_more_page() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn a_row_before_the_last_asks_nothing() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![key(KeyCode::Down)]).unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn a_burst_of_moves_on_the_last_row_asks_once() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![
        key(KeyCode::Char('G')),
        key(KeyCode::Char('j')),
        key(KeyCode::Down),
        key(KeyCode::Char('G')),
    ])
    .unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn a_refresh_that_read_no_more_pages_keeps_the_ask_waiting() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('j'))])
        .unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn staying_on_the_last_row_while_the_page_lands_asks_nothing_more() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2)]).unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn a_page_the_user_asked_for_selects_its_first_row_and_the_next_move_onto_the_last_asks_again() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2)]).unwrap();

    assert_eq!(h.app.prs.column().selected().unwrap().number, 4);
    assert_eq!(highlighted_row(&h.screen()), 10);
    h.run(vec![key(KeyCode::Char('G'))]).unwrap();
    assert_eq!(h.requests, vec![Request::MorePrs(0), Request::MorePrs(0)]);
}

#[test]
fn a_failed_page_keeps_the_rows_and_the_next_move_asks_again() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![failed(Stage::Prs, "gh: HTTP 504")]).unwrap();

    assert!(h.screen().contains("#3 c"), "{}", h.screen());
    assert!(h.screen().contains("gh: HTTP 504"), "{}", h.screen());
    h.run(vec![key(KeyCode::Char('j'))]).unwrap();
    assert_eq!(h.requests, vec![Request::MorePrs(0), Request::MorePrs(0)]);
}

#[test]
fn a_refresh_whose_later_page_failed_keeps_its_rows_and_the_selection_and_shows_the_error() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
    ])
    .unwrap();

    h.run(vec![prs_partly(0, three(), 46, 1, "gh: HTTP 504")])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("#3 c"), "{screen}");
    assert!(screen.contains("#4 d"), "{screen}");
    assert!(screen.contains("#6 f"), "{screen}");
    assert_eq!(h.app.prs.column().selected().unwrap().number, 5);
    assert!(screen.contains("PRs (46) ⚠"), "{screen}");
    assert!(screen.contains("gh: HTTP 504"), "{screen}");
}

#[test]
fn a_row_pushed_from_the_last_page_that_loaded_onto_the_one_that_failed_stays_selected() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
    ])
    .unwrap();

    h.run(vec![prs_partly(
        0,
        vec![pr(7, "g"), pr(1, "a"), pr(2, "b")],
        46,
        1,
        "gh: HTTP 504",
    )])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("#3 c"), "{screen}");
    assert_eq!(h.app.prs.column().selected().unwrap().number, 3);
}

#[test]
fn a_row_gone_from_a_page_before_the_last_that_loaded_goes_even_when_a_later_page_failed() {
    let mut h = Harness::with_size(160, 40);
    let mut nine = six();
    nine.extend([pr(7, "g"), pr(8, "h"), pr(9, "i")]);
    h.run(vec![prs_paged(0, nine, 46, 3)]).unwrap();

    h.run(vec![prs_partly(
        0,
        vec![pr(1, "a"), pr(3, "c"), pr(4, "d"), pr(5, "e"), pr(6, "f")],
        46,
        2,
        "gh: HTTP 504",
    )])
    .unwrap();

    let screen = h.screen();
    assert!(!screen.contains("#2 b"), "{screen}");
    assert!(screen.contains("#7 g"), "{screen}");
}

#[test]
fn an_ask_after_a_later_page_failed_waits_for_the_page_after_the_kept_ones() {
    let mut h = Harness::new();
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        prs_partly(0, three(), 46, 1, "gh: HTTP 504"),
        key(KeyCode::Char('G')),
    ])
    .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2), key(KeyCode::Char('j'))])
        .unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0)]);
}

#[test]
fn s_acts_on_a_row_a_refresh_brought_back_while_a_later_page_failed() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        prs_partly(0, three(), 46, 1, "gh: HTTP 504"),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(h.screen().contains("Manage #2"), "{}", h.screen());
}

#[test]
fn s_refuses_on_a_row_kept_from_a_page_that_failed() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        prs_partly(0, three(), 46, 1, "gh: HTTP 504"),
        key(KeyCode::Char('G')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(!h.screen().contains("Manage #6"), "{}", h.screen());
    assert!(
        h.screen()
            .contains("the last refresh failed; press r and try again"),
        "{}",
        h.screen()
    );
}

#[test]
fn s_refuses_on_every_row_once_a_whole_refresh_failed_after_a_later_page_failed() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, six(), 46, 2),
        prs_partly(0, three(), 46, 1, "gh: HTTP 504"),
        failed(Stage::Prs, "gh: HTTP 502"),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(!h.screen().contains("Manage #2"), "{}", h.screen());
    assert!(
        h.screen()
            .contains("the last refresh failed; press r and try again"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_refresh_whose_later_page_failed_drops_the_waiting_ask() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![
        prs_partly(0, three(), 46, 1, "gh: HTTP 504"),
        key(KeyCode::Char('j')),
    ])
    .unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(0), Request::MorePrs(0)]);
}

#[test]
fn a_page_the_user_asked_for_selects_its_first_row_in_screen_order() {
    let mut h = Harness::with_size(160, 30);
    let first = vec![pr(1, "a"), draft(2, "b"), draft(3, "c")];
    h.run(vec![
        prs_paged(0, first.clone(), 46, 1),
        key(KeyCode::Char('G')),
    ])
    .unwrap();

    let mut both = first;
    both.extend([draft(5, "e"), pr(4, "d")]);
    h.run(vec![prs_paged(0, both, 46, 2)]).unwrap();

    assert_eq!(h.app.prs.column().selected().unwrap().number, 4);
}

#[test]
fn a_page_the_user_moved_away_from_keeps_the_row_moved_to() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, three(), 46, 1),
        key(KeyCode::Char('G')),
        key(KeyCode::Char('k')),
    ])
    .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2)]).unwrap();

    assert_eq!(h.app.prs.column().selected().unwrap().number, 2);
}

#[test]
fn a_refresh_that_brings_more_rows_keeps_the_selection() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('j'))])
        .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2)]).unwrap();

    assert_eq!(h.app.prs.column().selected().unwrap().number, 2);
}

#[test]
fn a_mark_on_a_row_of_a_page_that_failed_comes_back_with_its_row() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, vec![pr(1, "a"), pr(2, "b")], 46, 2),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('c')),
        Ok(Input::CheckedOut(
            checkout_target(2, None),
            Err("not a clone".to_string().into()),
        )),
    ])
    .unwrap();

    h.run(vec![
        prs_partly(0, vec![pr(1, "a")], 46, 1, "gh: HTTP 504"),
        prs_paged(0, vec![pr(1, "a"), pr(2, "b")], 46, 2),
    ])
    .unwrap();

    assert!(
        h.screen().contains("! check out failed: not a clone"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_mark_on_a_row_kept_from_a_page_that_failed_stays_on_it() {
    let mut h = Harness::with_size(160, 30);
    h.run(vec![
        prs_paged(0, vec![pr(1, "a"), pr(2, "b")], 46, 2),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('c')),
        Ok(Input::CheckedOut(
            checkout_target(2, None),
            Err("not a clone".to_string().into()),
        )),
    ])
    .unwrap();

    h.run(vec![prs_partly(0, vec![pr(1, "a")], 46, 1, "gh: HTTP 504")])
        .unwrap();

    assert!(
        h.screen().contains("! check out failed: not a clone"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_mark_on_a_row_that_left_a_page_that_loaded_goes_even_when_a_later_page_failed() {
    let mut h = Harness::with_size(160, 40);
    h.run(vec![
        prs_paged(0, six(), 46, 3),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('c')),
        Ok(Input::CheckedOut(
            checkout_target(1, None),
            Err("not a clone".to_string().into()),
        )),
    ])
    .unwrap();

    h.run(vec![
        prs_partly(
            0,
            vec![pr(2, "b"), pr(3, "c"), pr(4, "d")],
            46,
            2,
            "gh: HTTP 504",
        ),
        prs_paged(0, six(), 46, 3),
    ])
    .unwrap();

    assert!(h.screen().contains("#1 a"), "{}", h.screen());
    assert!(!h.screen().contains("! check out failed"), "{}", h.screen());
}

#[test]
fn every_row_loaded_asks_nothing() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 3, 1)]).unwrap();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn the_last_match_of_a_filter_asks_nothing() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![
        key(KeyCode::Char('/')),
        key(KeyCode::Char('#')),
        key(KeyCode::Char('3')),
        key(KeyCode::Enter),
        key(KeyCode::Char('G')),
    ])
    .unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
}

#[test]
fn the_ask_names_the_tab_it_was_made_in() {
    let mut h = Harness::with_config(160, 12, two_tabs(20));
    h.run(vec![
        prs_in(0, three()),
        key(KeyCode::Tab),
        prs_paged(1, three(), 46, 1),
    ])
    .unwrap();
    h.requests.clear();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(1)]);
}

#[test]
fn each_tab_keeps_its_own_ask() {
    let mut h = Harness::with_config(160, 12, two_tabs(20));
    h.run(vec![
        prs_paged(0, three(), 46, 1),
        prs_paged(1, three(), 46, 1),
        key(KeyCode::Char('G')),
        key(KeyCode::Tab),
    ])
    .unwrap();
    h.requests.clear();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert_eq!(h.requests, vec![Request::MorePrs(1)]);
}

#[test]
fn a_dim_line_under_the_last_card_says_which_rows_load() {
    let mut h = Harness::with_config(160, 12, limit(3));
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert!(h.screen().contains("loading 4–6 of 46…"), "{}", h.screen());
}

#[test]
fn the_loading_line_stops_at_the_total() {
    let mut h = Harness::with_config(160, 30, limit(3));
    h.run(vec![prs_paged(0, six(), 7, 2)]).unwrap();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert!(h.screen().contains("loading 7–7 of 7…"), "{}", h.screen());
}

#[test]
fn the_loading_line_goes_once_the_page_lands() {
    let mut h = Harness::with_config(160, 30, limit(3));
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![prs_paged(0, six(), 46, 2)]).unwrap();

    assert!(!h.screen().contains("loading"), "{}", h.screen());
}

#[test]
fn the_loading_line_goes_when_the_page_fails() {
    let mut h = Harness::with_config(160, 12, limit(3));
    h.run(vec![prs_paged(0, three(), 46, 1), key(KeyCode::Char('G'))])
        .unwrap();

    h.run(vec![failed(Stage::Prs, "gh: HTTP 504")]).unwrap();

    assert!(!h.screen().contains("loading"), "{}", h.screen());
}

fn draft(number: u64, title: &str) -> conveyor::model::prs::PullRequest {
    let mut row = pr(number, title);
    row.is_draft = true;
    row
}

fn six() -> Vec<conveyor::model::prs::PullRequest> {
    let mut rows = three();
    rows.extend([pr(4, "d"), pr(5, "e"), pr(6, "f")]);
    rows
}

fn limit(limit: usize) -> Config {
    let mut config = Config::default();
    config.prs.limit = limit;
    config
}

fn two_tabs(limit: usize) -> Config {
    let mut config = Config::default();
    config.prs.limit = limit;
    config.prs.tab = vec![
        PrsTab {
            name: "mine".to_string(),
            query: "is:pr author:@me".to_string(),
            limit: None,
        },
        PrsTab {
            name: "review".to_string(),
            query: "is:pr review-requested:@me".to_string(),
            limit: None,
        },
    ];
    config
}
