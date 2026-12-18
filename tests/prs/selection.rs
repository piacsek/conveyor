use ratatui::crossterm::event::KeyCode;

use crate::helpers::three;
use conveyor::app::Row;
use conveyor::config::{Config, PrsTab};
use conveyor::model::prs::PullRequest;

use crate::support::{Harness, entry, key, pr, prs, prs_in, prs_paged, queue};

#[test]
fn shift_j_selects_the_cursor_card_and_the_one_below_and_moves_the_cursor_down() {
    let mut h = Harness::new();

    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    let screen = h.screen();
    assert_eq!(gutter(&screen, 1), "│▌", "{screen}");
    assert_eq!(gutter(&screen, 2), "│▌", "{screen}");
    assert_eq!(gutter(&screen, 4), "│▶", "{screen}");
    assert_eq!(gutter(&screen, 5), "│▌", "{screen}");
    assert_eq!(gutter(&screen, 7), "│ ", "{screen}");
    assert_eq!(h.app.prs.column().selected().map(|pr| pr.number), Some(2));
}

#[test]
fn the_column_title_counts_the_selected_pull_requests() {
    let mut h = Harness::new();

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('J')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    let title = h.screen().lines().next().unwrap_or_default().to_string();
    assert!(title.contains("3 selected"), "{title}");
}

#[test]
fn shift_k_selects_upwards_from_the_cursor() {
    let mut h = Harness::new();

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('G')),
        key(KeyCode::Char('K')),
    ])
    .unwrap();

    let screen = h.screen();
    assert_eq!(gutter(&screen, 1), "│ ", "{screen}");
    assert_eq!(gutter(&screen, 4), "│▶", "{screen}");
    assert_eq!(gutter(&screen, 7), "│▌", "{screen}");
}

#[test]
fn plain_j_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('j'))]).unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn plain_k_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('k'))]).unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn g_g_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('g')), key(KeyCode::Char('g'))])
        .unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn shift_g_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('G'))]).unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn focusing_another_column_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('l')), key(KeyCode::Char('h'))])
        .unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn switching_tab_clears_the_selection() {
    let mut h = Harness::with_config(160, 12, two_tabs());
    h.run(vec![prs_in(0, three()), key(KeyCode::Char('J'))])
        .unwrap();

    h.run(vec![key(KeyCode::Tab), key(KeyCode::BackTab)])
        .unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn typing_a_filter_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![prs(three()), key(KeyCode::Char('J'))]).unwrap();

    h.run(vec![key(KeyCode::Char('/')), key(KeyCode::Char('#'))])
        .unwrap();

    assert!(h.app.selected_pulls().is_empty());
}

#[test]
fn shift_j_in_another_column_selects_nothing() {
    let mut h = Harness::new();
    h.run(vec![
        prs(three()),
        queue(vec![entry(1, 1, "dev", "a"), entry(2, 2, "dev", "b")]),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    assert!(h.app.selected_pulls().is_empty());
    assert_eq!(gutter(&h.screen(), 1), "│ ", "{}", h.screen());
}

#[test]
fn esc_clears_the_selection_before_closing_the_details_pane() {
    let mut h = Harness::new();
    h.run(vec![
        prs(three()),
        key(KeyCode::Char('d')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    h.run(vec![key(KeyCode::Esc)]).unwrap();

    assert!(h.app.selected_pulls().is_empty());
    assert!(h.app.details);
}

#[test]
fn a_selected_pull_request_gone_after_a_refresh_leaves_the_selection() {
    let mut h = Harness::new();
    h.run(vec![
        prs(three()),
        key(KeyCode::Char('J')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    h.run(vec![prs(vec![pr(1, "a"), pr(3, "c"), pr(4, "d")])])
        .unwrap();

    assert_eq!(h.app.selected_pulls().len(), 2);
    let title = h.screen().lines().next().unwrap_or_default().to_string();
    assert!(title.contains("2 selected"), "{title}");
}

#[test]
fn the_help_names_shift_j_and_shift_k() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("J K"), "{screen}");
    assert!(screen.contains("select a range down / up"), "{screen}");
}

#[test]
fn shift_j_onto_the_last_loaded_row_keeps_the_range_and_asks_for_no_page() {
    let mut h = Harness::new();
    h.run(vec![prs_paged(0, three(), 46, 1)]).unwrap();

    h.run(vec![key(KeyCode::Char('J')), key(KeyCode::Char('J'))])
        .unwrap();

    assert!(h.requests.is_empty(), "{:?}", h.requests);
    assert_eq!(h.app.prs.column().selected().map(|pr| pr.number), Some(3));
    assert_eq!(h.app.selected_pulls().len(), 3);
}

#[test]
fn a_page_asked_before_a_range_move_lands_without_moving_the_cursor_or_the_range() {
    let mut h = Harness::new();
    h.run(vec![
        prs_paged(0, three(), 46, 1),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('k')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    h.run(vec![prs_paged(
        0,
        (1..=6).map(|n| pr(n, "x")).collect(),
        46,
        2,
    )])
    .unwrap();

    let selected = h.app.selected_pulls();
    assert_eq!(h.app.prs.column().selected().map(|pr| pr.number), Some(3));
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0], pr(2, "x").key());
    assert_eq!(selected[1], pr(3, "x").key());
}

#[test]
fn j_back_onto_the_last_row_while_its_page_is_on_the_way_moves_the_cursor_onto_it() {
    let mut h = Harness::new();
    h.run(vec![
        prs_paged(0, three(), 46, 1),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('K')),
        key(KeyCode::Char('j')),
    ])
    .unwrap();

    h.run(vec![prs_paged(
        0,
        (1..=6).map(|n| pr(n, "x")).collect(),
        46,
        2,
    )])
    .unwrap();

    assert_eq!(h.app.prs.column().selected().map(|pr| pr.number), Some(4));
}

#[test]
fn a_page_whose_new_row_sorts_inside_the_range_clears_the_selection() {
    let mut h = Harness::new();
    h.run(vec![
        prs_paged(0, vec![pr(1, "a"), pr(2, "b"), draft(3)], 46, 1),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('k')),
        key(KeyCode::Char('J')),
    ])
    .unwrap();

    h.run(vec![prs_paged(
        0,
        vec![pr(1, "a"), pr(2, "b"), draft(3), pr(4, "d")],
        46,
        2,
    )])
    .unwrap();

    assert_eq!(h.app.prs.column().selected().map(|pr| pr.number), Some(3));
    assert!(h.app.selected_pulls().is_empty());
}

fn gutter(screen: &str, row: usize) -> String {
    screen
        .lines()
        .nth(row)
        .unwrap_or_default()
        .chars()
        .take(2)
        .collect()
}

fn two_tabs() -> Config {
    let mut config = Config::default();
    config.prs.tab = ["mine", "review"]
        .into_iter()
        .map(|name| PrsTab {
            name: name.to_string(),
            query: format!("is:pr {name}"),
            limit: None,
        })
        .collect();
    config
}

fn draft(number: u64) -> PullRequest {
    let mut pull = pr(number, "draft");
    pull.is_draft = true;
    pull
}
