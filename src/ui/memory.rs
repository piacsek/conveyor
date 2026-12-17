use std::time::{Duration, UNIX_EPOCH};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Block, Borders, Chart, Clear, Dataset, GraphType, Padding, Paragraph,
};

use crate::app::{MemoryRead, MemoryView};
use crate::config::Icons;
use crate::model::memory::{PodMemory, Resource, split_running};
use crate::text::{clock, display_width, truncate, wrap};
use crate::ui::style::dim;
use crate::ui::timeline::draw_timeline;
use crate::ui::usage::icon;

const MAX_WIDTH: u16 = 80;
const MAX_HEIGHT: u16 = 24;
const MIN_PLOT_WIDTH: usize = 24;
const MIN_PLOT_ROWS: usize = 5;
const SEPARATOR: usize = 3;
const SPLIT_WIDTH: usize = 2 * MIN_PLOT_WIDTH + SEPARATOR;
const HINT: &str = "h/l resource · d pods · r re-read · Esc close";
const RESOURCE_GAP: &str = "  ";
const MARK: &str = "━ ";
const GAP: &str = "  ";
pub(super) const REPLACED: Color = Color::DarkGray;
const COLOURS: [Color; 6] = [
    Color::Cyan,
    Color::Yellow,
    Color::Magenta,
    Color::Green,
    Color::Blue,
    Color::Red,
];

pub(crate) fn draw_memory(
    frame: &mut Frame,
    area: Rect,
    view: &MemoryView,
    (utc_offset_secs, icons): (i32, Icons),
) {
    let resource = resource_line(view.resource, icons);
    let most = if view.timeline {
        2 * MAX_WIDTH
    } else {
        MAX_WIDTH
    };
    let popup = area.centered(
        Constraint::Length(area.width.min(most)),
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
    let [upper, hint] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(Line::styled(truncate(HINT, width), dim())),
        hint,
    );
    if view.timeline
        && let Some(Ok(read)) = &view.read
        && read.pods.iter().any(|pod| !pod.samples.is_empty())
    {
        return draw_split(frame, upper, view, read, resource, utc_offset_secs);
    }
    let [resources, body] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(upper);
    frame.render_widget(Paragraph::new(resource), resources);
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

fn draw_split(
    frame: &mut Frame,
    area: Rect,
    view: &MemoryView,
    read: &MemoryRead,
    resource: Line<'static>,
    utc_offset_secs: i32,
) {
    let [upper, scope] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    frame.render_widget(
        Paragraph::new(scope_line(read, usize::from(area.width), utc_offset_secs)),
        scope,
    );
    let deployment = &view.target.deployment;
    if usize::from(area.width) < SPLIT_WIDTH {
        let [resources, body] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(upper);
        frame.render_widget(Paragraph::new(resource), resources);
        return draw_timeline(frame, body, read, deployment, utc_offset_secs);
    }
    let half = u16::try_from((usize::from(area.width) - SEPARATOR) / 2).unwrap_or(u16::MAX);
    let [left, _, right] = Layout::horizontal([
        Constraint::Length(half),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(upper);
    let [resources, plot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(left);
    frame.render_widget(Paragraph::new(resource), resources);
    if usize::from(plot.height) < MIN_PLOT_ROWS {
        note(frame, plot, "too short for the chart");
    } else {
        let (running, replaced) = split_running(&read.pods, read.at);
        let lines = lines(&running, &replaced);
        frame.render_widget(chart(&lines, &read.pods, utc_offset_secs), plot);
    }
    let block = Block::new()
        .borders(Borders::LEFT)
        .padding(Padding::left(1));
    let pods = block.inner(right);
    frame.render_widget(block, right);
    draw_timeline(frame, pods, read, deployment, utc_offset_secs);
}

fn scope_line(read: &MemoryRead, width: usize, utc_offset_secs: i32) -> Line<'static> {
    Line::styled(
        truncate(
            &format!("read at {}", clock(read.at, utc_offset_secs)),
            width,
        ),
        dim(),
    )
}

fn title(system: &str, env: &str) -> String {
    if system.is_empty() {
        format!(" {env} ")
    } else {
        format!(" {system} · {env} ")
    }
}

fn resource_line(shown: Resource, icons: Icons) -> Line<'static> {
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
        let nerd = match resource {
            Resource::Memory => '\u{f035b}',
            Resource::Cpu => '\u{f0e7}',
        };
        spans.push(Span::styled(
            format!("{}{}", icon(icons, nerd), resource.name()),
            style,
        ));
    }
    Line::from(spans)
}

fn draw_read(frame: &mut Frame, body: Rect, read: &MemoryRead, utc_offset_secs: i32) {
    let width = usize::from(body.width);
    let lines_left = usize::from(body.height).saturating_sub(1 + MIN_PLOT_ROWS);
    let (running, replaced) = split_running(&read.pods, read.at);
    let legend = legend(&running, replaced.len(), width, lines_left.max(1));
    let scope = scope_line(read, width, utc_offset_secs);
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
    let lines = lines(&running, &replaced);
    frame.render_widget(chart(&lines, &read.pods, utc_offset_secs), plot);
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

fn lines(running: &[&PodMemory], replaced: &[&PodMemory]) -> Vec<(Color, Vec<(f64, f64)>)> {
    let grey = replaced.iter().map(|pod| (REPLACED, points(pod)));
    let coloured = running
        .iter()
        .enumerate()
        .map(|(index, pod)| (colour(index), points(pod)));
    grey.chain(coloured).collect()
}

fn points(pod: &PodMemory) -> Vec<(f64, f64)> {
    pod.samples
        .iter()
        .map(|sample| (sample.at as f64, f64::from(sample.hundredths) / 100.0))
        .collect()
}

fn chart<'a>(
    lines: &'a [(Color, Vec<(f64, f64)>)],
    pods: &[PodMemory],
    utc_offset_secs: i32,
) -> Chart<'a> {
    let (first, last) = window(pods);
    let top = top(pods);
    let datasets: Vec<Dataset<'a>> = lines
        .iter()
        .map(|(colour, points)| {
            Dataset::default()
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(*colour))
                .data(points)
        })
        .collect();
    let at = |secs: i64| minute(secs, utc_offset_secs);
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

pub(super) fn window(pods: &[PodMemory]) -> (i64, i64) {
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
    (first, last)
}

pub(super) fn minute(secs: i64, utc_offset_secs: i32) -> String {
    let time = UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or_default());
    clock(time, utc_offset_secs)[..5].to_string()
}

fn top(pods: &[PodMemory]) -> u32 {
    let highest = pods
        .iter()
        .flat_map(|pod| pod.samples.iter().map(|sample| sample.hundredths))
        .max()
        .unwrap_or_default();
    highest.div_ceil(1000).max(1) * 10
}

pub(super) fn colour(index: usize) -> Color {
    COLOURS[index % COLOURS.len()]
}

struct Entry {
    colour: Color,
    name: String,
    pods: usize,
}

fn legend(
    running: &[&PodMemory],
    replaced: usize,
    width: usize,
    most: usize,
) -> Vec<Line<'static>> {
    let room = width.saturating_sub(display_width(MARK));
    let mut entries: Vec<Entry> = running
        .iter()
        .enumerate()
        .map(|(index, pod)| Entry {
            colour: colour(index),
            name: tail(&pod.pod, room),
            pods: 1,
        })
        .collect();
    if replaced > 0 {
        entries.push(Entry {
            colour: REPLACED,
            name: format!("{replaced} replaced"),
            pods: replaced,
        });
    }
    let mut rows = packed(&entries, width);
    let mut more = None;
    if rows.len() > most {
        rows.truncate(most);
        let pods = |row: &[usize]| row.iter().map(|&entry| entries[entry].pods).sum::<usize>();
        let shown: usize = rows.iter().map(|row| pods(row)).sum();
        let mut hidden = running.len() + replaced - shown;
        loop {
            let last = rows.last_mut().expect("at least one legend line");
            let used = used(&entries, last);
            let count = format!("+{hidden} more");
            let gap = if last.is_empty() { 0 } else { GAP.len() };
            if last.is_empty() || used + gap + display_width(&count) <= width {
                more = Some(count);
                break;
            }
            hidden += last.pop().map_or(0, |entry| entries[entry].pods);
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
                let entry = &entries[entry];
                spans.push(Span::styled(MARK, Style::default().fg(entry.colour)));
                spans.push(Span::raw(entry.name.clone()));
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

fn packed(entries: &[Entry], width: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    for entry in 0..entries.len() {
        let gap = if row.is_empty() { 0 } else { GAP.len() };
        if !row.is_empty() && used(entries, &row) + gap + entry_width(&entries[entry].name) > width
        {
            rows.push(std::mem::take(&mut row));
        }
        row.push(entry);
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

fn used(entries: &[Entry], row: &[usize]) -> usize {
    let names: usize = row
        .iter()
        .map(|&entry| entry_width(&entries[entry].name))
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
