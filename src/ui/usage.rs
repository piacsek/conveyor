use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::config::Icons;
use crate::model::usage::{PodUsage, ReplicaSetUsage};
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

const HOT: u32 = 85;

pub(crate) fn warnings(usage: Option<&ReplicaSetUsage>, icons: Icons) -> Vec<Vec<Span<'static>>> {
    let hot = |label: &str, nerd: char, value: Option<u32>| {
        value.filter(|percent| *percent >= HOT).map(|percent| {
            let name = match icons {
                Icons::Plain => label.to_string(),
                Icons::Nerd => nerd.to_string(),
            };
            (
                percent,
                Span::styled(
                    format!("{name} {percent}%"),
                    Style::default().fg(band(percent)),
                ),
            )
        })
    };
    let cpu = hot("CPU", '\u{f0e7}', usage.and_then(|usage| usage.cpu));
    let memory = hot("Mem", '\u{f035b}', usage.and_then(|usage| usage.memory));
    let both: Vec<Span<'static>> = match (&cpu, &memory) {
        (Some((_, cpu)), Some((_, memory))) => vec![cpu.clone(), Span::raw("  "), memory.clone()],
        _ => cpu
            .iter()
            .chain(memory.iter())
            .map(|(_, span)| span.clone())
            .collect(),
    };
    let higher: Vec<Span<'static>> = match (cpu, memory) {
        (Some(cpu), Some(memory)) if memory.0 > cpu.0 => vec![memory.1],
        (Some(cpu), _) => vec![cpu.1],
        (None, memory) => memory.into_iter().map(|(_, span)| span).collect(),
    };
    vec![both, higher, Vec::new()]
}

pub(crate) fn icon(icons: Icons, nerd: char) -> String {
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
