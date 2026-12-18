use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::text::{display_width, pad_right, truncate};
use crate::ui::style::{ACCENT, BAR, CURSOR, INDENT, dim};

pub(crate) fn card(
    selected: bool,
    glyph: (char, Color),
    icons: Vec<(char, Color)>,
    title: String,
    right: Vec<Span<'static>>,
    rest: Vec<Vec<Span<'static>>>,
    width: usize,
) -> Vec<Line<'static>> {
    let icon_width = 2 * icons.len();
    let right_width: usize = right.iter().map(|span| display_width(&span.content)).sum();
    let title_width = width.saturating_sub(INDENT + icon_width + right_width + 1);
    let emphasis = if selected {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let bar = || {
        if selected {
            Span::styled(BAR, Style::default().fg(ACCENT))
        } else {
            Span::raw(" ")
        }
    };
    let mut first = vec![
        bar(),
        Span::raw(" "),
        Span::styled(glyph.0.to_string(), Style::default().fg(glyph.1)),
        Span::raw(" "),
    ];
    for (icon, color) in icons {
        first.push(Span::styled(icon.to_string(), Style::default().fg(color)));
        first.push(Span::raw(" "));
    }
    first.extend([
        Span::styled(pad_right(&title, title_width), emphasis),
        Span::raw(" "),
    ]);
    first.extend(right);
    let mut lines = vec![Line::from(first)];
    lines.extend(rest.into_iter().map(|spans| {
        let mut line = vec![bar(), Span::raw(" ".repeat(INDENT - 1))];
        line.extend(spans);
        Line::from(line)
    }));
    lines
}

pub(crate) fn chosen(card: Vec<Line<'static>>, cursor: bool) -> Vec<Line<'static>> {
    card.into_iter()
        .enumerate()
        .map(|(i, mut line)| {
            let mark = if cursor && i == 0 { CURSOR } else { BAR };
            if let Some(first) = line.spans.first_mut() {
                *first = Span::styled(mark, Style::default().fg(ACCENT));
            }
            line
        })
        .collect()
}

pub(crate) fn dimmed(text: String) -> Vec<Span<'static>> {
    vec![Span::styled(text, dim())]
}

pub(crate) fn meta(parts: &[String], width: usize) -> Vec<Span<'static>> {
    let text: Vec<&str> = parts
        .iter()
        .map(String::as_str)
        .filter(|part| !part.is_empty())
        .collect();
    vec![Span::styled(
        truncate(&text.join(" · "), width.saturating_sub(INDENT)),
        dim(),
    )]
}

pub(crate) fn quiet(card: Vec<Line<'static>>) -> Vec<Line<'static>> {
    let mut lines = card.into_iter();
    lines
        .next()
        .into_iter()
        .chain(lines.filter_map(red_part))
        .collect()
}

fn red_part(mut line: Line<'static>) -> Option<Line<'static>> {
    let last = line
        .spans
        .iter()
        .rposition(|span| span.style.fg == Some(Color::Red))?;
    line.spans.truncate(last + 1);
    Some(line)
}
