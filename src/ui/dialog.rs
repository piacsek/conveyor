use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Padding, Paragraph};

use crate::app::{BatchMenu, Menu, Pending};
use crate::config::UpdateMethod;
use crate::model::prs::StatusChange;
use crate::text::{cells, display_width, wrap};
use crate::ui::style::dim;

const HINT: &str = "y confirms · any other key cancels";
const MAX_INNER: usize = 56;
const MAX_LINES: usize = 3;

fn question(pending: &Pending, label: &str) -> String {
    match pending {
        Pending::Merge(target) => format!("merge {label} {}", target.title),
        Pending::UpdateBranch(target) => {
            let verb = match target.method {
                UpdateMethod::Merge => "update",
                UpdateMethod::Rebase => "rebase",
            };
            format!("{verb} branch of {label} {}", target.title)
        }
        Pending::Status(target) => match target.change {
            StatusChange::EnableAutoMerge { .. } => {
                format!("enable auto-merge for {label} {}", target.title)
            }
            StatusChange::Enqueue { jump: true, .. } => {
                format!("move to the front {label} {}", target.title)
            }
            StatusChange::Enqueue { .. } => {
                format!("add to the merge queue {label} {}", target.title)
            }
            StatusChange::Approve { .. } => format!("approve {label} {}", target.title),
            StatusChange::Dequeue { .. } => {
                format!("remove from the merge queue {label} {}", target.title)
            }
            _ => format!("close {label} {}", target.title),
        },
        Pending::Watch(target) => format!("watch {label} {}", target.title),
        Pending::Sync(target) => format!(
            "sync {} ({}, ↓{} behind main)",
            target.app, target.env, target.behind
        ),
    }
}

fn warning(pending: &Pending, retries: u32, update: UpdateMethod) -> Option<String> {
    match pending {
        Pending::Status(target)
            if matches!(target.change, StatusChange::Enqueue { jump: true, .. }) =>
        {
            Some("The merge groups behind it are rebuilt and their checks restart.".to_string())
        }
        Pending::Watch(_) => {
            let reruns = match retries {
                0 => "It merges once its checks pass; failing checks are not rerun.".to_string(),
                1 => "It merges once its checks pass and reruns failing checks once.".to_string(),
                _ => format!(
                    "It merges once its checks pass and reruns failing checks up to {retries} times."
                ),
            };
            let behind = if update == UpdateMethod::Rebase || retries == 0 {
                "On a base without a merge queue it stops if its branch falls behind."
            } else {
                "On a base without a merge queue it also updates a behind branch, which spends a retry."
            };
            Some(format!("{reruns} {behind}"))
        }
        _ => None,
    }
}

pub(crate) fn draw_confirm(
    frame: &mut Frame,
    area: Rect,
    pending: &Pending,
    label: &str,
    retries: u32,
    update: UpdateMethod,
) {
    let room = usize::from(area.width.saturating_sub(8)).min(MAX_INNER);
    let mut lines = wrap(&question(pending, label), room.saturating_sub(1), MAX_LINES);
    if let Some(last) = lines.last_mut() {
        last.push('?');
    }
    let warning = warning(pending, retries, update)
        .map(|warning| wrap(&warning, room, usize::MAX))
        .unwrap_or_default();
    let hint = wrap(HINT, room, 2);
    let inner = lines
        .iter()
        .chain(&warning)
        .chain(&hint)
        .map(|line| display_width(line))
        .max()
        .unwrap_or(0)
        .min(room);
    let gap = usize::from(!warning.is_empty());
    let height = lines.len() + warning.len() + gap + hint.len() + 3;
    let mut text: Vec<Line> = lines.into_iter().map(Line::from).collect();
    if !warning.is_empty() {
        text.push(Line::default());
        text.extend(warning.into_iter().map(Line::from));
    }
    text.push(Line::default());
    text.extend(
        hint.into_iter()
            .map(|line| Line::from(Span::styled(line, dim()))),
    );
    let dialog = area.centered(
        Constraint::Length(cells(inner).saturating_add(4)),
        Constraint::Length(cells(height)),
    );
    frame.render_widget(Clear, dialog);
    frame.render_widget(
        Paragraph::new(text).block(
            Block::bordered()
                .title("Confirm")
                .padding(Padding::horizontal(1)),
        ),
        dialog,
    );
}

const OFFER_LINES: usize = 2;

pub(crate) fn draw_manage(frame: &mut Frame, area: Rect, menu: &Menu) {
    let room = usize::from(area.width.saturating_sub(8)).min(MAX_INNER);
    let offers: Vec<(String, bool)> = menu
        .offers
        .iter()
        .flat_map(|offer| {
            let text = match &offer.choice {
                Ok(_) => offer.label.clone(),
                Err(reason) => format!("{} · {reason}", offer.label),
            };
            let live = offer.choice.is_ok();
            wrap(&text, room.saturating_sub(3), OFFER_LINES)
                .into_iter()
                .enumerate()
                .map(move |(i, line)| {
                    let lead = if i == 0 {
                        format!("{}  ", offer.key)
                    } else {
                        "   ".to_string()
                    };
                    (format!("{lead}{line}"), live)
                })
        })
        .collect();
    let inner = offers
        .iter()
        .map(|(line, _)| line.chars().count())
        .chain([menu.title.chars().count()])
        .max()
        .unwrap_or(0)
        .min(room);
    let height = offers.len() + 2;
    let text: Vec<Line> = offers
        .into_iter()
        .map(|(line, live)| {
            if live {
                Line::from(line)
            } else {
                Line::from(Span::styled(line, dim()))
            }
        })
        .collect();
    let dialog = area.centered(
        Constraint::Length(cells(inner).saturating_add(4)),
        Constraint::Length(cells(height)),
    );
    frame.render_widget(Clear, dialog);
    frame.render_widget(
        Paragraph::new(text).block(
            Block::bordered()
                .title(menu.title.clone())
                .padding(Padding::horizontal(1)),
        ),
        dialog,
    );
}

pub(crate) fn draw_batch(frame: &mut Frame, area: Rect, menu: &BatchMenu) {
    let total = menu.keys.len();
    if menu.closing {
        let question = format!("close {total} PRs? y/n");
        draw_box(frame, area, "Confirm", vec![Line::from(question)]);
        return;
    }
    let lines: Vec<(String, String, bool)> = menu
        .lines
        .iter()
        .map(|line| {
            (
                format!("{}  {}", line.key, line.label),
                format!("{} of {total}", line.count),
                line.count > 0,
            )
        })
        .collect();
    let room = usize::from(area.width.saturating_sub(8)).min(MAX_INNER);
    let inner = lines
        .iter()
        .map(|(left, right, _)| display_width(left) + 2 + display_width(right))
        .chain([display_width(&menu.title())])
        .max()
        .unwrap_or(0)
        .min(room);
    let text = lines
        .into_iter()
        .map(|(left, right, live)| {
            let gap = inner.saturating_sub(display_width(&left) + display_width(&right));
            let line = format!("{left}{}{right}", " ".repeat(gap));
            if live {
                Line::from(line)
            } else {
                Line::from(Span::styled(line, dim()))
            }
        })
        .collect();
    draw_box(frame, area, &menu.title(), text);
}

fn draw_box(frame: &mut Frame, area: Rect, title: &str, text: Vec<Line<'static>>) {
    let inner = text
        .iter()
        .map(Line::width)
        .chain([display_width(title)])
        .max()
        .unwrap_or(0);
    let dialog = area.centered(
        Constraint::Length(cells(inner).saturating_add(4)),
        Constraint::Length(cells(text.len() + 2)),
    );
    frame.render_widget(Clear, dialog);
    frame.render_widget(
        Paragraph::new(text).block(
            Block::bordered()
                .title(title.to_string())
                .padding(Padding::horizontal(1)),
        ),
        dialog,
    );
}
