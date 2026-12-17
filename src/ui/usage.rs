use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::config::Icons;
use crate::model::usage::PodUsage;
use crate::ui::style::dim;

pub(crate) fn usage_spans(usage: Option<&PodUsage>, icons: Icons) -> Vec<Span<'static>> {
    vec![
        Span::raw("  "),
        segment(
            icon(icons, '\u{f0e7}'),
            "CPU",
            usage.and_then(|usage| usage.cpu),
        ),
        Span::raw("  "),
        segment(
            icon(icons, '\u{f035b}'),
            "Mem",
            usage.and_then(|usage| usage.memory),
        ),
    ]
}

fn icon(icons: Icons, nerd: char) -> String {
    match icons {
        Icons::Plain => String::new(),
        Icons::Nerd => format!("{nerd} "),
    }
}

fn segment(icon: String, label: &str, value: Option<u32>) -> Span<'static> {
    match value {
        Some(percent) => Span::styled(
            format!("{icon}{label} {percent}%"),
            Style::default().fg(band(percent)),
        ),
        None => Span::styled(format!("{icon}{label} –"), dim()),
    }
}

fn band(percent: u32) -> Color {
    match percent {
        0..70 => Color::Green,
        70..85 => Color::Yellow,
        85..95 => Color::Indexed(208),
        _ => Color::Red,
    }
}
