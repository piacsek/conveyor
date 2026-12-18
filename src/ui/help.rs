use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::app::{App, Stage};
use crate::config::{Icons, Key, Keys, Titles};
use crate::model::builds::BuildStatus;
use crate::model::deployed::Health;
use crate::model::prs::CheckState;
use crate::text::{cells, display_width, pad_right};
use crate::ui::details::scrolled;
use crate::ui::style::{ACCENT, build_glyph, dim, eye, glyph, health_icon, pr_glyph};

const MOVE: &str = "MOVE";
const VIEW: &str = "VIEW";
const OPEN: &str = "OPEN";
const ACT: &str = "ACT";
const OTHER: &str = "OTHER";

pub const KEYS: [(&str, &str, &str); 25] = [
    (MOVE, "j k ↓ ↑", "select down / up"),
    (MOVE, "J K", "select a range down / up"),
    (MOVE, "h l", "focus column"),
    (MOVE, TAB_KEYS, "next / previous tab"),
    (MOVE, "1-9", "nth tab"),
    (MOVE, "z", "zoom the column"),
    (VIEW, "d", "details"),
    (VIEW, "C-d C-u", "scroll details"),
    (VIEW, "L", "log of failed step"),
    (VIEW, "H", "merge queue health"),
    (VIEW, "h l", "chart resource"),
    (VIEW, "d", "chart pods"),
    (VIEW, "/", "filter"),
    (VIEW, "Esc", "close / clear / dismiss"),
    (VIEW, "Z", "zen: titles, failures"),
    (OPEN, "p", "the pull request"),
    (OPEN, "b", "the build"),
    (OPEN, "y", "copy pull request URL"),
    (OPEN, "Y", "copy build URL"),
    (ACT, "S", "manage the row"),
    (ACT, "r", "refresh focused"),
    (ACT, "R", "refresh all"),
    (OTHER, "c", "changelog"),
    (OTHER, "?", "help"),
    (OTHER, "q", "quit"),
];

const LEFT: [&str; 2] = [MOVE, VIEW];
const RIGHT: [&str; 3] = [OPEN, ACT, OTHER];
const PAD: usize = 2;
const GAP: usize = 3;
const LEGEND_GAP: &str = "   ";

pub fn column_name(stage: Stage, titles: &Titles) -> &str {
    custom_title(stage, titles).unwrap_or(match stage {
        Stage::Prs => "My PRs",
        Stage::Queue => "Merge queue",
        Stage::Builds => "Main builds",
        Stage::Deployed => "Deployed",
    })
}

pub fn custom_title(stage: Stage, titles: &Titles) -> Option<&str> {
    match stage {
        Stage::Prs => titles.prs.as_deref(),
        Stage::Queue => titles.queue.as_deref(),
        Stage::Builds => titles.builds.as_deref(),
        Stage::Deployed => titles.deployed.as_deref(),
    }
}

/// `KEYS` with `p` and `b` saying what they do in the focused column: the keys are the same
/// everywhere, their target is not.
pub fn keys_for(stage: Stage, keys: &Keys) -> Vec<(&'static str, String, &'static str)> {
    KEYS.iter()
        .map(|(group, key, what)| {
            let shown = match *key {
                TAB_KEYS => format!("{} {}", label(keys.next_tab), label(keys.previous_tab)),
                key => key.to_string(),
            };
            let what = match (*key, stage) {
                ("p", Stage::Builds | Stage::Deployed) => "the merged pull request",
                ("b", Stage::Prs) => "the failing check, else the first",
                ("b", Stage::Queue) => "the merge-group run",
                ("b", Stage::Builds) => "the run",
                ("b", Stage::Deployed) => "the main build for this sha",
                _ => what,
            };
            (*group, shown, what)
        })
        .collect()
}

const TAB_KEYS: &str = "Tab S-Tab";

fn label(key: Key) -> String {
    match key {
        Key::Char(c) => c.to_string(),
        Key::Tab => "Tab".to_string(),
        Key::BackTab => "S-Tab".to_string(),
        Key::Ctrl(c) => format!("C-{c}"),
    }
}

type Item = ((char, Color), &'static str, &'static str);

fn legend(stage: Stage, icons: Icons) -> Vec<Item> {
    let icon_gap = match icons {
        Icons::Plain => " ",
        Icons::Nerd => "  ",
    };
    let runs = |queued| {
        vec![
            (build_glyph(BuildStatus::Success), " ", "passed"),
            (build_glyph(BuildStatus::Failure), " ", "failed"),
            (build_glyph(BuildStatus::Running), " ", "running"),
            (build_glyph(BuildStatus::Queued), " ", queued),
            (build_glyph(BuildStatus::Cancelled), " ", "cancelled"),
            (build_glyph(BuildStatus::Unknown), " ", "unknown"),
        ]
    };
    match stage {
        Stage::Prs => vec![
            (glyph(CheckState::Success), " ", "passed"),
            (glyph(CheckState::Failure), " ", "failed"),
            (glyph(CheckState::Pending), " ", "running"),
            (glyph(CheckState::None), " ", "no checks"),
            (glyph(CheckState::Unknown), " ", "unknown"),
            (pr_glyph(icons, false, false), icon_gap, "open"),
            (pr_glyph(icons, false, true), icon_gap, "queued"),
            (pr_glyph(icons, true, false), icon_gap, "draft"),
            (eye(icons), icon_gap, "watched"),
        ],
        Stage::Queue => {
            let mut items = runs("waiting");
            items.insert(4, (glyph(CheckState::None), " ", "no checks"));
            items
        }
        Stage::Builds => runs("queued"),
        Stage::Deployed => vec![
            (('✓', Color::Green), " ", "at main"),
            (('◐', Color::Yellow), " ", "behind or rolling out"),
            (('○', Color::DarkGray), " ", "not in Main builds"),
            (('✗', Color::Red), " ", "error"),
        ]
        .into_iter()
        .chain(
            [
                (Health::Warning(String::new()), "warning"),
                (Health::Alert(String::new()), "alert"),
                (Health::Unread, "pods not read"),
            ]
            .iter()
            .filter_map(|(health, what)| health_icon(health).map(|icon| (icon, " ", *what))),
        )
        .collect(),
    }
}

type Row = (Vec<Span<'static>>, usize);

fn group_rows(groups: &[&str], keys: &[(&'static str, String, &'static str)]) -> Vec<Row> {
    let entries: Vec<_> = keys
        .iter()
        .filter(|(group, _, _)| groups.contains(group))
        .collect();
    let key_width = entries
        .iter()
        .map(|(_, key, _)| display_width(key))
        .max()
        .unwrap_or(0);
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let mut rows: Vec<Row> = Vec::new();
    for group in groups {
        if !rows.is_empty() {
            rows.push((Vec::new(), 0));
        }
        rows.push((
            vec![Span::styled(group.to_string(), Style::new().fg(ACCENT))],
            display_width(group),
        ));
        for (_, key, what) in entries.iter().filter(|(g, _, _)| g == group) {
            rows.push((
                vec![
                    Span::styled(pad_right(key, key_width), bold),
                    Span::raw("  "),
                    Span::styled(*what, dim()),
                ],
                key_width + 2 + display_width(what),
            ));
        }
    }
    rows
}

fn widest(rows: &[Row]) -> usize {
    rows.iter().map(|(_, width)| *width).max().unwrap_or(0)
}

fn side_by_side(left: Vec<Row>, right: Vec<Row>) -> Vec<Row> {
    let left_width = widest(&left);
    let height = left.len().max(right.len());
    let mut left = left.into_iter();
    let mut right = right.into_iter();
    (0..height)
        .map(|_| {
            let (mut spans, width) = left.next().unwrap_or_default();
            let (more, more_width) = right.next().unwrap_or_default();
            if more_width == 0 {
                return (spans, width);
            }
            spans.push(Span::raw(" ".repeat(left_width - width + GAP)));
            spans.extend(more);
            (spans, left_width + GAP + more_width)
        })
        .collect()
}

fn legend_lines(items: Vec<Item>, width: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = vec![(Vec::new(), 0)];
    for ((glyph, color), gap, what) in items {
        let item = 1 + gap.len() + display_width(what);
        let last = rows.last_mut().expect("a row");
        if last.1 > 0 && last.1 + LEGEND_GAP.len() + item > width {
            rows.push((Vec::new(), 0));
        }
        let last = rows.last_mut().expect("a row");
        if last.1 > 0 {
            last.0.push(Span::raw(LEGEND_GAP));
            last.1 += LEGEND_GAP.len();
        }
        last.0
            .push(Span::styled(glyph.to_string(), Style::new().fg(color)));
        last.0.push(Span::styled(format!("{gap}{what}"), dim()));
        last.1 += item;
    }
    rows
}

pub(crate) fn draw_help(frame: &mut Frame, app: &mut App, area: Rect) {
    let stage = app.focus;
    let ui = &app.config.ui;
    let keys = keys_for(stage, &ui.keys);
    let left = group_rows(&LEFT, &keys);
    let right = group_rows(&RIGHT, &keys);
    let two = widest(&left) + GAP + widest(&right);
    let rows = if two + 2 * PAD + 2 <= usize::from(area.width) {
        side_by_side(left, right)
    } else {
        group_rows(&[MOVE, VIEW, OPEN, ACT, OTHER], &keys)
    };
    let content = widest(&rows) + 2 * PAD;
    let inner = content.min(usize::from(area.width.saturating_sub(2)));
    let legend = legend_lines(legend(stage, ui.icons), inner.saturating_sub(2 * PAD));
    let pad = || Span::raw(" ".repeat(PAD));
    let lines: Vec<Line> =
        std::iter::once(Line::default())
            .chain(rows.into_iter().map(|(spans, _)| {
                Line::from(std::iter::once(pad()).chain(spans).collect::<Vec<_>>())
            }))
            .chain(std::iter::once(Line::default()))
            .chain(legend.into_iter().map(|(spans, _)| {
                Line::from(std::iter::once(pad()).chain(spans).collect::<Vec<_>>())
            }))
            .collect();
    let height = cells(lines.len()).saturating_add(2);
    let dialog = area.centered(
        Constraint::Length(cells(inner).saturating_add(2)),
        Constraint::Length(height),
    );
    let (_, (scroll, arrows)) = scrolled(dialog, lines.len(), app.help_scroll);
    app.help_scroll = scroll;
    app.help_overflows = !arrows.is_empty();
    let title = format!(
        "Keys · {}{arrows}",
        column_name(stage, &app.config.ui.titles)
    );
    frame.render_widget(Clear, dialog);
    frame.render_widget(
        Paragraph::new(lines).scroll((scroll, 0)).block(
            Block::bordered()
                .title(title)
                .title_bottom(Line::from("? or Esc close").right_aligned()),
        ),
        dialog,
    );
}
