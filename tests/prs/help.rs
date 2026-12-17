use conveyor::app::Mode;
use conveyor::config::{Config, Icons, Key};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::{Color, Modifier};

use crate::helpers::three;
use crate::support::{Harness, key, prs};

#[test]
fn the_help_is_a_box_centred_in_the_body_as_wide_as_its_content() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    let lines: Vec<&str> = screen.lines().collect();
    let top = lines
        .iter()
        .position(|line| line.contains("Keys · My PRs"))
        .expect("the box's top border");
    let bottom = lines
        .iter()
        .position(|line| line.contains('└'))
        .expect("the box's bottom border");
    let left = cell_of(&screen, "┌");
    let right = 159 - cell_of(&screen, "┐");
    assert!(left > 0, "{screen}");
    assert!(left.abs_diff(right) <= 1, "{screen}");
    assert!(top > 0, "{screen}");
    assert!(top.abs_diff(38 - bottom) <= 1, "{screen}");
}

#[test]
fn the_help_groups_the_keys_in_two_columns_when_they_fit() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(line_with(&screen, "MOVE").contains("OPEN"), "{screen}");
    assert!(screen.contains("VIEW"), "{screen}");
    assert!(screen.contains("ACT"), "{screen}");
    assert!(screen.contains("OTHER"), "{screen}");
}

#[test]
fn the_help_stacks_the_groups_in_one_column_when_two_do_not_fit() {
    let mut h = Harness::with_size(60, 60);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(!line_with(&screen, "MOVE").contains("OPEN"), "{screen}");
    assert!(
        row_of(&screen, "VIEW") < row_of(&screen, "OPEN"),
        "{screen}"
    );
    assert!(row_of(&screen, "OPEN") < row_of(&screen, "ACT"), "{screen}");
    assert!(
        row_of(&screen, "ACT") < row_of(&screen, "OTHER"),
        "{screen}"
    );
}

#[test]
fn every_key_has_a_line_of_its_own() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(
        !line_with(&screen, "refresh focused").contains("refresh all"),
        "{screen}"
    );
    assert!(
        !line_with(&screen, "copy pull request URL").contains("copy build URL"),
        "{screen}"
    );
    assert!(
        !line_with(&screen, "log of failed step").contains("merge queue health"),
        "{screen}"
    );
}

#[test]
fn shift_z_is_listed_for_zen() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(
        line_with(&screen, "zen: titles, failures").contains("Z  "),
        "{screen}"
    );
}

#[test]
fn keys_are_bold_descriptions_dim_and_headings_in_the_accent_colour() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    let heading = position_of(&screen, "MOVE");
    let quit = position_of(&screen, "quit");
    let q = (quit.0 - 3, quit.1);
    assert_eq!(h.cell(heading.0, heading.1).fg, Color::Cyan);
    assert!(h.cell(quit.0, quit.1).modifier.contains(Modifier::DIM));
    assert!(h.cell(q.0, q.1).modifier.contains(Modifier::BOLD));
}

#[test]
fn the_help_of_my_prs_says_what_p_and_b_open_there_and_explains_its_glyphs() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("Keys · My PRs"), "{screen}");
    assert!(
        screen.contains("the failing check, else the first"),
        "{screen}"
    );
    assert!(screen.contains("○ no checks"), "{screen}");
    assert!(screen.contains("≈ draft"), "{screen}");
    assert!(screen.contains("? unknown"), "{screen}");
}

#[test]
fn a_nerd_font_icon_in_the_legend_gets_two_cells_like_on_the_cards() {
    let mut config = Config::default();
    config.ui.icons = Icons::Nerd;
    let mut h = Harness::with_config(160, 40, config);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(screen.contains("\u{f441}  watched"), "{screen}");
    assert!(screen.contains("✓ passed"), "{screen}");
}

#[test]
fn the_help_of_the_merge_queue_says_what_b_opens_there_and_explains_its_glyphs() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![key(KeyCode::Char('l')), key(KeyCode::Char('?'))])
        .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Keys · Merge queue"), "{screen}");
    assert!(screen.contains("the merge-group run"), "{screen}");
    assert!(screen.contains("○ waiting"), "{screen}");
    assert!(screen.contains("○ no checks"), "{screen}");
    assert!(screen.contains("? unknown"), "{screen}");
}

#[test]
fn the_help_of_main_builds_says_what_p_and_b_open_there_and_explains_its_glyphs() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('?')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Keys · Main builds"), "{screen}");
    assert!(screen.contains("the merged pull request"), "{screen}");
    assert!(screen.contains("the run"), "{screen}");
    assert!(screen.contains("⊘ cancelled"), "{screen}");
    assert!(screen.contains("? unknown"), "{screen}");
    assert!(!screen.contains("no checks"), "{screen}");
}

#[test]
fn the_help_of_deployed_says_what_p_and_b_open_there_and_explains_its_glyphs() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('?')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Keys · Deployed"), "{screen}");
    assert!(screen.contains("the merged pull request"), "{screen}");
    assert!(screen.contains("the main build for this sha"), "{screen}");
    assert!(screen.contains("✓ at main"), "{screen}");
    assert!(screen.contains("◐ behind or rolling out"), "{screen}");
    assert!(screen.contains("○ not in Main builds"), "{screen}");
    assert!(screen.contains("✗ error"), "{screen}");
    assert!(screen.contains("⚠ warning"), "{screen}");
    assert!(screen.contains("‼ alert"), "{screen}");
    assert!(screen.contains("? pods not read"), "{screen}");
}

#[test]
fn the_help_lists_h_and_l_for_the_chart_resource() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(
        line_with(&screen, "chart resource").contains("h l"),
        "{screen}"
    );
}

#[test]
fn the_help_lists_d_for_the_chart_pods() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(line_with(&screen, "chart pods").contains(" d "), "{screen}");
}

#[test]
fn on_a_short_terminal_j_scrolls_the_help_until_every_key_was_shown() {
    let mut h = Harness::with_size(80, 18);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();
    assert!(line_with(&h.screen(), "Keys · My PRs").contains('↓'));
    let mut seen = h.screen();
    for _ in 0..40 {
        h.run(vec![key(KeyCode::Char('j'))]).unwrap();
        seen.push_str(&h.screen());
    }

    assert!(seen.contains("select down / up"), "select down / up");
    assert!(seen.contains("focus column"), "focus column");
    assert!(seen.contains("next / previous tab"), "next / previous tab");
    assert!(seen.contains("nth tab"), "nth tab");
    assert!(seen.contains("zoom the column"), "zoom the column");
    assert!(seen.contains("details"), "details");
    assert!(seen.contains("scroll details"), "scroll details");
    assert!(seen.contains("log of failed step"), "log of failed step");
    assert!(seen.contains("merge queue health"), "merge queue health");
    assert!(seen.contains("chart resource"), "chart resource");
    assert!(seen.contains("chart pods"), "chart pods");
    assert!(seen.contains("filter"), "filter");
    assert!(
        seen.contains("close / clear / dismiss"),
        "close / clear / dismiss"
    );
    assert!(seen.contains("the pull request"), "the pull request");
    assert!(
        seen.contains("the failing check, else the first"),
        "the failing check, else the first"
    );
    assert!(
        seen.contains("copy pull request URL"),
        "copy pull request URL"
    );
    assert!(seen.contains("copy build URL"), "copy build URL");
    assert!(seen.contains("manage the row"), "manage the row");
    assert!(seen.contains("refresh focused"), "refresh focused");
    assert!(seen.contains("refresh all"), "refresh all");
    assert!(seen.contains("changelog"), "changelog");
    assert!(seen.contains("help"), "help");
    assert!(seen.contains("quit"), "quit");
    assert!(line_with(&h.screen(), "Keys · My PRs").contains('↑'));
    assert_eq!(h.app.mode, Mode::Help);
}

#[test]
fn k_scrolls_the_help_back_up() {
    let mut h = Harness::with_size(80, 18);

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('?')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('k')),
    ])
    .unwrap();

    assert_eq!(h.app.help_scroll, 1);
}

#[test]
fn q_closes_a_scrolled_help_without_quitting_and_the_next_help_starts_at_the_top() {
    let mut h = Harness::with_size(80, 18);

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('?')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('q')),
    ])
    .unwrap();
    assert_eq!(h.app.mode, Mode::Normal);
    assert!(h.screen().contains("#1 a"), "{}", h.screen());

    h.run(vec![key(KeyCode::Char('?'))]).unwrap();
    assert_eq!(h.app.help_scroll, 0);
}

#[test]
fn esc_closes_a_scrolled_help() {
    let mut h = Harness::with_size(80, 18);

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('?')),
        key(KeyCode::Char('j')),
        key(KeyCode::Esc),
    ])
    .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn the_help_says_how_to_scroll_and_close_it() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    let last = screen.lines().last().unwrap_or_default();
    assert!(last.starts_with("any key returns"), "{last}");
    assert!(
        line_with(&screen, "└").contains("? or Esc close"),
        "{screen}"
    );
}

#[test]
fn a_help_taller_than_the_body_says_j_and_k_scroll_it() {
    let mut h = Harness::with_size(80, 18);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    let last = screen.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("j/k scroll · any other key returns"),
        "{last}"
    );
}

#[test]
fn j_closes_a_help_that_fits_like_any_other_key() {
    let mut h = Harness::with_size(160, 40);

    h.run(vec![
        prs(three()),
        key(KeyCode::Char('?')),
        key(KeyCode::Char('j')),
    ])
    .unwrap();

    assert_eq!(h.app.mode, Mode::Normal);
}

#[test]
fn my_prs_keeps_two_columns_at_80_cells_with_esc_naming_the_dismissed_error() {
    let mut h = Harness::with_size(80, 40);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert!(line_with(&screen, "MOVE").contains("OPEN"), "{screen}");
    assert!(screen.contains("close / clear / dismiss"), "{screen}");
}

#[test]
fn a_wide_tab_key_keeps_its_description_in_line_with_the_others() {
    let mut config = Config::default();
    config.ui.keys.next_tab = Key::Char('修');
    config.ui.keys.previous_tab = Key::Char('复');
    let mut h = Harness::with_config(160, 40, config);

    h.run(vec![prs(three()), key(KeyCode::Char('?'))]).unwrap();

    let screen = h.screen();
    assert_eq!(
        cell_of(&screen, "next / previous tab"),
        cell_of(&screen, "focus column"),
        "{screen}"
    );
}

fn line_with<'a>(screen: &'a str, text: &str) -> &'a str {
    screen
        .lines()
        .find(|line| line.contains(text))
        .expect("a line with that text")
}

fn row_of(screen: &str, text: &str) -> usize {
    screen
        .lines()
        .position(|line| line.contains(text))
        .expect("a line with that text")
}

fn cell_of(screen: &str, text: &str) -> usize {
    let line = line_with(screen, text);
    line[..line.find(text).unwrap()].chars().count()
}

fn position_of(screen: &str, text: &str) -> (u16, u16) {
    let x = u16::try_from(cell_of(screen, text)).unwrap();
    let y = u16::try_from(row_of(screen, text)).unwrap();
    (x, y)
}
