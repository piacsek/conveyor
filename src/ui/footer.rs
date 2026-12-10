use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::config::Icons;
use crate::text::{cells, refreshed};
use crate::ui::style::{ACCENT, dim};

const ZEN: char = '\u{262f}';

fn status(app: &App) -> Option<String> {
    if let Some(notice) = &app.notice {
        return Some(notice.clone());
    }
    if let Some(error) = app.focused_error() {
        return Some(error.to_string());
    }
    app.filter().map(|query| {
        let (visible, total) = app.focused_counts();
        let cursor = if app.editing_filter() { "▏" } else { "" };
        format!("/{query}{cursor}  {visible}/{total}")
    })
}

fn footer_text(app: &App) -> String {
    status(app)
        .or_else(|| {
            app.focused_fetched_at()
                .map(|at| refreshed(at, app.now, app.utc_offset_secs))
        })
        .unwrap_or_default()
}

const DEMO: &str = "demo";

pub fn logo(icons: Icons) -> Line<'static> {
    let mark = match icons {
        Icons::Plain => Span::styled("\u{25aa}\u{2500}\u{25aa}\u{2500}\u{25aa}\u{25b8}", dim()),
        Icons::Nerd => Span::styled("\u{f01a8}", Style::new().fg(ACCENT)),
    };
    Line::from(vec![
        mark,
        Span::styled(format!(" conveyor v{}", env!("CARGO_PKG_VERSION")), dim()),
    ])
}

pub(crate) fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    if app.zen {
        let text = match status(app) {
            Some(status) => format!("{ZEN} {status}"),
            None => ZEN.to_string(),
        };
        let left = draw_right(frame, app, None, area);
        frame.render_widget(Paragraph::new(text), left);
        return;
    }
    let text = if app.any_refreshing() {
        format!("{} {}", app.spinner(), footer_text(app))
    } else {
        footer_text(app)
    };
    let left = draw_right(frame, app, Some(logo(app.config.ui.icons)), area);
    frame.render_widget(Paragraph::new(text), left);
}

pub(crate) fn draw_overlay_footer(frame: &mut Frame, app: &App, hint: &str, area: Rect) {
    let text = app.notice.as_deref().unwrap_or(hint);
    let left = draw_right(frame, app, None, area);
    frame.render_widget(Paragraph::new(text.to_string()), left);
}

fn draw_right(frame: &mut Frame, app: &App, logo: Option<Line<'static>>, area: Rect) -> Rect {
    let mut spans = Vec::new();
    if app.demo {
        spans.push(Span::styled(
            DEMO,
            Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(logo) = logo {
        if app.demo {
            spans.push(Span::raw(" "));
        }
        spans.extend(logo.spans);
    }
    let line = Line::from(spans);
    let width = cells(line.width());
    let gap = u16::from(width > 0);
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(width + gap)]).areas(area);
    frame.render_widget(Paragraph::new(line).right_aligned(), right);
    left
}
