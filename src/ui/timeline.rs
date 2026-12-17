use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::MemoryRead;
use crate::model::memory::{PodMemory, RUNNING_WITHIN_SECS, split_running};
use crate::text::{display_width, pad_right};
use crate::ui::memory::{REPLACED, colour, minute, window};
use crate::ui::style::dim;

const INDENT: &str = "  ";
const BAR: &str = "━";
const ENDED: &str = "╸";

struct Group<'a> {
    name: &'a str,
    start: i64,
    pods: Vec<&'a PodMemory>,
}

pub(super) fn draw_timeline(
    frame: &mut Frame,
    area: Rect,
    read: &MemoryRead,
    deployment: &str,
    utc_offset_secs: i32,
) {
    let (running, _) = split_running(&read.pods, read.at);
    let groups = groups(&read.pods);
    let (first, last) = window(&read.pods);
    let labels = read
        .pods
        .iter()
        .map(|pod| display_width(INDENT) + display_width(suffix(&pod.pod)))
        .max()
        .unwrap_or_default()
        + 1;
    let bars = usize::from(area.width).saturating_sub(labels);
    let column = |at: i64| {
        let span = usize::try_from(last - first).unwrap_or(1).max(1);
        let offset = usize::try_from(at - first).unwrap_or_default();
        offset * bars.saturating_sub(1) / span
    };
    let mut rows: Vec<(Line<'static>, usize)> = Vec::new();
    let mut lines = vec![
        Line::raw("Pods"),
        Line::styled(
            format!(
                "{}{}",
                " ".repeat(labels),
                axis(bars, first, last, utc_offset_secs)
            ),
            dim(),
        ),
    ];
    let prefix = format!("{deployment}-");
    for group in &groups {
        let name = group.name.strip_prefix(&prefix).unwrap_or(group.name);
        let header = if group.start > first + RUNNING_WITHIN_SECS {
            format!("{name} ▾ {}", minute(group.start, utc_offset_secs))
        } else {
            name.to_string()
        };
        rows.push((Line::raw(header), 0));
        for pod in &group.pods {
            let place = running.iter().position(|known| known.pod == pod.pod);
            let start = column(pod.samples.first().map_or(first, |sample| sample.at));
            let (end, tip, style) = match place {
                Some(place) => (
                    bars.saturating_sub(1),
                    BAR,
                    Style::default().fg(colour(place)),
                ),
                None => (
                    column(pod.samples.last().map_or(first, |sample| sample.at)),
                    ENDED,
                    Style::default().fg(REPLACED),
                ),
            };
            let label = pad_right(&format!("{INDENT}{}", suffix(&pod.pod)), labels);
            let bar = Line::from(vec![
                Span::raw(label),
                Span::raw(" ".repeat(start)),
                Span::styled(
                    format!("{}{tip}", BAR.repeat(end.saturating_sub(start))),
                    style,
                ),
            ]);
            rows.push((bar, 1));
        }
    }
    let room = usize::from(area.height).saturating_sub(lines.len());
    if rows.len() > room && room > 0 {
        let hidden: usize = rows[room - 1..].iter().map(|(_, pods)| pods).sum();
        rows.truncate(room - 1);
        rows.push((Line::styled(format!("+{hidden} more"), dim()), 0));
    }
    lines.extend(rows.into_iter().map(|(line, _)| line));
    frame.render_widget(Paragraph::new(lines), area);
}

fn axis(bars: usize, first: i64, last: i64, utc_offset_secs: i32) -> String {
    let mut line = String::new();
    let labels = [first, first + (last - first) / 2, last];
    let width = 5;
    let places = [
        0,
        bars.saturating_sub(width) / 2,
        bars.saturating_sub(width),
    ];
    for (at, place) in labels.into_iter().zip(places) {
        if place < line.len() + usize::from(!line.is_empty()) || place + width > bars {
            continue;
        }
        line.push_str(&" ".repeat(place - line.len()));
        line.push_str(&minute(at, utc_offset_secs));
    }
    line
}

fn groups(pods: &[PodMemory]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for pod in pods.iter().filter(|pod| !pod.samples.is_empty()) {
        let name = replica_set(&pod.pod);
        let start = pod.samples[0].at;
        match groups.iter_mut().find(|group| group.name == name) {
            Some(group) => {
                group.start = group.start.min(start);
                group.pods.push(pod);
            }
            None => groups.push(Group {
                name,
                start,
                pods: vec![pod],
            }),
        }
    }
    groups.sort_by(|a, b| a.start.cmp(&b.start).then(a.name.cmp(b.name)));
    for group in &mut groups {
        group.pods.sort_by(|a, b| a.pod.cmp(&b.pod));
    }
    groups
}

fn replica_set(pod: &str) -> &str {
    pod.rsplit_once('-').map_or(pod, |(set, _)| set)
}

fn suffix(pod: &str) -> &str {
    pod.rsplit_once('-').map_or(pod, |(_, suffix)| suffix)
}
