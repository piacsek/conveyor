use conveyor::app::K9sTarget;
use conveyor::ui::splash::Splash;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

#[test]
fn the_splash_centres_the_environment_and_its_context_and_namespace() {
    let lines = render(&target("uat", "acme-staging", "acme-web"), 40, 6);

    assert_eq!(lines[0], "");
    assert_eq!(lines[1], "");
    assert_eq!(lines[2], "           Opening k9s on uat");
    assert_eq!(lines[3], "         acme-staging / acme-web");
    assert_eq!(lines[4], "");
    assert_eq!(lines[5], "");
}

#[test]
fn an_empty_namespace_is_left_out_with_its_separator() {
    let lines = render(&target("uat", "acme-staging", ""), 40, 6);

    assert_eq!(lines[3], "              acme-staging");
}

#[test]
fn an_empty_context_is_left_out_with_its_separator() {
    let lines = render(&target("uat", "", "acme-web"), 40, 6);

    assert_eq!(lines[3], "                acme-web");
}

#[test]
fn with_neither_context_nor_namespace_only_the_environment_line_shows() {
    let lines = render(&target("uat", "", ""), 40, 5);

    assert_eq!(lines[1], "");
    assert_eq!(lines[2], "           Opening k9s on uat");
    assert_eq!(lines[3], "");
}

#[test]
fn a_narrow_terminal_cuts_each_line_with_an_ellipsis() {
    let lines = render(&target("uat", "acme-staging", "acme-web"), 12, 4);

    assert_eq!(lines[1], "Opening k9s…");
    assert_eq!(lines[2], "acme-stagin…");
}

#[test]
fn a_wide_environment_name_is_cut_in_display_cells() {
    let lines = render(&target("修复修复", "acme-staging", "acme-web"), 18, 4);

    assert_eq!(lines[1], "Opening k9s on 修 …");
}

#[test]
fn a_terminal_one_row_high_keeps_the_environment_line() {
    let lines = render(&target("uat", "acme-staging", "acme-web"), 40, 1);

    assert_eq!(lines[0], "           Opening k9s on uat");
}

fn target(env: &str, context: &str, namespace: &str) -> K9sTarget {
    let place = K9sTarget {
        context: context.to_string(),
        namespace: namespace.to_string(),
        ..Default::default()
    };
    K9sTarget {
        env: env.to_string(),
        ..place
    }
}

fn render(target: &K9sTarget, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| frame.render_widget(Splash(target), frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(usize::from(width))
        .map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}
