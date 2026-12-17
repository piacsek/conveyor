use std::time::{Duration, UNIX_EPOCH};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Block, Chart, Clear, Dataset, GraphType, Padding, Paragraph};

use crate::app::{MemoryRead, MemoryView};
use crate::model::memory::{PodMemory, Resource};
use crate::text::{clock, display_width, truncate, wrap};
use crate::ui::style::dim;

const MAX_WIDTH: u16 = 80;
const MAX_HEIGHT: u16 = 24;
const MIN_PLOT_WIDTH: usize = 24;
const MIN_PLOT_ROWS: usize = 5;
const HINT: &str = "h/l resource · r re-read · Esc close";
const RESOURCE_GAP: &str = "  ";
const MARK: &str = "━ ";
const GAP: &str = "  ";
const COLOURS: [Color; 6] = [
    Color::Cyan,
    Color::Yellow,
    Color::Magenta,
    Color::Green,
    Color::Blue,
    Color::Red,
];

pub(crate) fn draw_memory(frame: &mut Frame, area: Rect, view: &MemoryView, utc_offset_secs: i32) {
    let popup = area.centered(
        Constraint::Length(area.width.min(MAX_WIDTH)),
        Constraint::Length(area.height.min(MAX_HEIGHT)),
    );
    let block = Block::bordered()
        .title(truncate(
            &title(&view.target.system, &view.target.env),
            usize::from(popup.width.saturating_sub(2)),
        ))
        .padding(Padding::horizontal(1));
    let inner = block.inner(popup);
    frame.render_widget(Clear, popup);
    frame.render_widget(block, popup);
    let width = usize::from(inner.width);
    let [resources, body, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(resource_line(view.resource)), resources);
    frame.render_widget(
        Paragraph::new(Line::styled(truncate(HINT, width), dim())),
        hint,
    );
    let height = usize::from(body.height);
    let lines = match &view.read {
        None => vec![Line::raw(truncate(
            &format!("reading {} from New Relic…", view.resource.noun()),
            width,
        ))],
        Some(Err(failure)) => wrap(&failure.to_string(), width, height)
            .into_iter()
            .map(|line| Line::styled(line, Style::default().fg(Color::Red)))
            .collect(),
        Some(Ok(read)) if read.pods.iter().all(|pod| pod.samples.is_empty()) => {
            let empty = format!(
                "no samples in the last hour for container {} in {}",
                view.target.deployment, view.target.namespace
            );
            wrap(&empty, width, height)
                .into_iter()
                .map(Line::raw)
                .collect()
        }
        Some(Ok(read)) => return draw_read(frame, body, read, utc_offset_secs),
    };
    frame.render_widget(Paragraph::new(lines), body);
}

fn title(system: &str, env: &str) -> String {
    if system.is_empty() {
        format!(" {env} ")
    } else {
        format!(" {system} · {env} ")
    }
}

fn resource_line(shown: Resource) -> Line<'static> {
    let mut spans = Vec::new();
    for resource in Resource::ALL {
        if !spans.is_empty() {
            spans.push(Span::raw(RESOURCE_GAP));
        }
        let style = if resource == shown {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            dim()
        };
        spans.push(Span::styled(resource.name(), style));
    }
    Line::from(spans)
}

fn draw_read(frame: &mut Frame, body: Rect, read: &MemoryRead, utc_offset_secs: i32) {
    let width = usize::from(body.width);
    let lines_left = usize::from(body.height).saturating_sub(1 + MIN_PLOT_ROWS);
    let legend = legend(&read.pods, width, lines_left.max(1));
    let scope = Line::styled(
        truncate(
            &format!("read at {}", clock(read.at, utc_offset_secs)),
            width,
        ),
        dim(),
    );
    let tail = legend.len() + 1;
    let room = usize::from(body.height).saturating_sub(tail);
    if width < MIN_PLOT_WIDTH {
        return note(frame, body, "too narrow for the chart");
    }
    if room < MIN_PLOT_ROWS {
        return note(frame, body, "too short for the chart");
    }
    let [plot, below] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(u16::try_from(tail).unwrap_or(u16::MAX)),
    ])
    .areas(body);
    let points = points(&read.pods);
    frame.render_widget(chart(&points, &read.pods, utc_offset_secs), plot);
    let mut lines = legend;
    lines.push(scope);
    frame.render_widget(Paragraph::new(lines), below);
}

fn note(frame: &mut Frame, body: Rect, text: &str) {
    frame.render_widget(
        Paragraph::new(Line::raw(truncate(text, usize::from(body.width)))),
        body,
    );
}

fn points(pods: &[PodMemory]) -> Vec<Vec<(f64, f64)>> {
    pods.iter()
        .map(|pod| {
            pod.samples
                .iter()
                .map(|sample| (sample.at as f64, f64::from(sample.hundredths) / 100.0))
                .collect()
        })
        .collect()
}

fn chart<'a>(points: &'a [Vec<(f64, f64)>], pods: &[PodMemory], utc_offset_secs: i32) -> Chart<'a> {
    let first = pods
        .iter()
        .flat_map(|pod| pod.samples.iter().map(|sample| sample.at))
        .min()
        .unwrap_or_default();
    let last = pods
        .iter()
        .flat_map(|pod| pod.samples.iter().map(|sample| sample.at))
        .max()
        .unwrap_or_default()
        .max(first + 60);
    let top = top(pods);
    let datasets: Vec<Dataset<'a>> = points
        .iter()
        .enumerate()
        .map(|(index, points)| {
            Dataset::default()
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(colour(index)))
                .data(points)
        })
        .collect();
    let at = |secs: i64| {
        let time = UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or_default());
        clock(time, utc_offset_secs)[..5].to_string()
    };
    Chart::new(datasets)
        .x_axis(
            Axis::default()
                .bounds([first as f64, last as f64])
                .labels([at(first), at(first + (last - first) / 2), at(last)])
                .style(dim()),
        )
        .y_axis(
            Axis::default()
                .bounds([0.0, f64::from(top)])
                .labels(["0%".to_string(), format!("{}%", top / 2), format!("{top}%")])
                .style(dim()),
        )
        .legend_position(None)
}

fn top(pods: &[PodMemory]) -> u32 {
    let highest = pods
        .iter()
        .flat_map(|pod| pod.samples.iter().map(|sample| sample.hundredths))
        .max()
        .unwrap_or_default();
    highest.div_ceil(1000).max(1) * 10
}

fn colour(index: usize) -> Color {
    COLOURS[index % COLOURS.len()]
}

fn legend(pods: &[PodMemory], width: usize, most: usize) -> Vec<Line<'static>> {
    let room = width.saturating_sub(display_width(MARK));
    let entries: Vec<(usize, String)> = pods
        .iter()
        .enumerate()
        .map(|(index, pod)| (index, tail(&pod.pod, room)))
        .collect();
    let mut rows = packed(&entries, width);
    let mut more = None;
    if rows.len() > most {
        rows.truncate(most);
        let shown = |rows: &[Vec<usize>]| rows.iter().map(Vec::len).sum::<usize>();
        let mut hidden = entries.len() - shown(&rows);
        loop {
            let last = rows.last_mut().expect("at least one legend line");
            let used = used(&entries, last);
            let count = format!("+{hidden} more");
            let gap = if last.is_empty() { 0 } else { GAP.len() };
            if last.is_empty() || used + gap + display_width(&count) <= width {
                more = Some(count);
                break;
            }
            last.pop();
            hidden += 1;
        }
    }
    let count = rows.len();
    rows.into_iter()
        .enumerate()
        .map(|(row, indexes)| {
            let mut spans: Vec<Span<'static>> = Vec::new();
            for &entry in &indexes {
                if !spans.is_empty() {
                    spans.push(Span::raw(GAP));
                }
                let (index, name) = &entries[entry];
                spans.push(Span::styled(MARK, Style::default().fg(colour(*index))));
                spans.push(Span::raw(name.clone()));
            }
            if row + 1 == count
                && let Some(more) = &more
            {
                if !spans.is_empty() {
                    spans.push(Span::raw(GAP));
                }
                spans.push(Span::styled(more.clone(), dim()));
            }
            Line::from(spans)
        })
        .collect()
}

fn packed(entries: &[(usize, String)], width: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    for entry in 0..entries.len() {
        let gap = if row.is_empty() { 0 } else { GAP.len() };
        if !row.is_empty() && used(entries, &row) + gap + entry_width(&entries[entry].1) > width {
            rows.push(std::mem::take(&mut row));
        }
        row.push(entry);
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

fn used(entries: &[(usize, String)], row: &[usize]) -> usize {
    let names: usize = row
        .iter()
        .map(|&entry| entry_width(&entries[entry].1))
        .sum();
    names + GAP.len() * row.len().saturating_sub(1)
}

fn entry_width(name: &str) -> usize {
    display_width(MARK) + display_width(name)
}

fn tail(name: &str, width: usize) -> String {
    if display_width(name) <= width {
        return name.to_string();
    }
    let keep = width.saturating_sub(1);
    let mut start = 0;
    while display_width(&name[start..]) > keep {
        start += name[start..].chars().next().map_or(1, char::len_utf8);
    }
    format!("…{}", &name[start..])
}
