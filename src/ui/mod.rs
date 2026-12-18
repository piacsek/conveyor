mod card;
pub mod changelog;
mod columns;
mod details;
mod dialog;
mod footer;
mod health;
pub mod help;
mod link;
mod memory;
mod rows;
pub mod splash;
mod style;
mod timeline;
mod usage;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, Mode, Stage};
use crate::text::cells;
use crate::ui::changelog::draw_changelog;
use crate::ui::columns::{bare_title, draw_column};
use crate::ui::details::draw_details;
use crate::ui::dialog::{draw_batch, draw_confirm, draw_manage};
use crate::ui::footer::{draw_footer, draw_overlay_footer};
use crate::ui::health::draw_health;
use crate::ui::help::draw_help;
use crate::ui::memory::draw_memory;
use crate::ui::style::dim;

pub use crate::ui::footer::logo;
pub use crate::ui::help::KEYS;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [body, footer] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
    if app.mode == Mode::Changelog {
        draw_changelog(frame, app, body);
        draw_overlay_footer(
            frame,
            app,
            "j/k C-d/C-u scroll · any other key returns",
            footer,
        );
        return;
    }
    if app.mode == Mode::Help {
        draw_help(frame, app, body);
        let hint = if app.help_overflows {
            "j/k scroll · any other key returns"
        } else {
            "any key returns"
        };
        draw_overlay_footer(frame, app, hint, footer);
        return;
    }
    let whole = body;
    let four_fit = body.width >= app.config.ui.min_column_width * cells(Stage::ALL.len());
    let body = if app.details {
        let split = [
            Constraint::Fill(1),
            Constraint::Percentage(app.config.ui.details_percent),
        ];
        let min = app.config.ui.min_column_width;
        let [left, right] = Layout::horizontal(split).areas(body);
        let beside = app.zoom && four_fit && left.width >= min && right.width >= min;
        let [columns, details] = if beside {
            [left, right]
        } else {
            Layout::vertical(split).areas(body)
        };
        draw_details(frame, app, details, beside);
        columns
    } else {
        body
    };
    draw_footer(frame, app, footer);
    if app.zoom {
        draw_column(frame, app, app.focus, body, true);
    } else if !four_fit {
        draw_column_bar(frame, app, body);
    } else {
        let columns = Layout::horizontal([Constraint::Fill(1); 4]).split(body);
        for (stage, area) in Stage::ALL.into_iter().zip(columns.iter()) {
            draw_column(frame, app, stage, *area, true);
        }
    }
    if let Mode::Confirm(pending) = &app.mode {
        let label = pending
            .pull()
            .map(|(repo, number)| app.prs.label(repo, number))
            .unwrap_or_default();
        draw_confirm(
            frame,
            whole,
            pending,
            &label,
            app.config.prs.watch_retries,
            app.config.prs.update_method,
        );
    }
    if let Mode::Manage(menu) = &app.mode {
        draw_manage(frame, whole, menu);
    }
    if let Mode::Batch(menu) = &app.mode {
        draw_batch(frame, whole, menu);
    }
    if let Mode::Health(view) = &app.mode {
        let view = view.clone();
        draw_health(frame, whole, app, &view);
    }
    if let Mode::Memory(view) = &app.mode {
        draw_memory(
            frame,
            whole,
            view,
            (app.utc_offset_secs, app.config.ui.icons),
        );
    }
}

fn draw_column_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    let [bar, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let mut spans = Vec::new();
    for (i, stage) in Stage::ALL.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" │ "));
        }
        let style = if stage == app.focus {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            dim()
        };
        spans.push(Span::styled(bare_title(app, stage), style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), bar);
    draw_column(frame, app, app.focus, body, false);
}
