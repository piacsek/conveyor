use std::time::{Duration, SystemTime};

use chrono::{DateTime, Datelike, FixedOffset, Months, Utc};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Padding, Paragraph};

use crate::app::{App, HealthView, Reading};
use crate::config::Icons;
use crate::model::health::{Period, Pull, Totals, adds_at, bars, kicks_at, step, totals};
use crate::text::{clock, display_width, pad_right, truncate, wrap};
use crate::ui::columns::tab_line;
use crate::ui::style::{ACCENT, dim};

const MAX_WIDTH: u16 = 80;
const MAX_HEIGHT: u16 = 30;
const MAX_PLOT_ROWS: usize = 12;
const MIN_CHART: usize = 3;
const TITLED_CHART: usize = MIN_CHART + 1;
const HINT: &str = "←/→ period · h/l bar · t rate · b open · r refresh · R re-read · Esc close";
const RATE_HINT: &str =
    "←/→ period · h/l bar · t count · b open · r refresh · R re-read · Esc close";
const READING: &str = "reading pull requests…";
const WAITING: &str = "waiting for GitHub's rate limit…";
const SWEEP_CELLS: usize = 24;
const SWEEP_STEP_MS: u128 = 250;
const EIGHTHS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const GAP: &str = "   ";
const KICKED: Color = Color::Red;
const KICKED_ROW: &str = "├ kicked";

pub(crate) fn draw_health(frame: &mut Frame, area: Rect, app: &mut App, view: &HealthView) {
    let popup = area.centered(
        Constraint::Length(area.width.min(MAX_WIDTH)),
        Constraint::Length(area.height.min(MAX_HEIGHT)),
    );
    let block = Block::bordered()
        .title(format!(" merge queue health · {} ", view.key.repo))
        .padding(Padding::horizontal(1));
    let inner = block.inner(popup);
    let width = usize::from(inner.width);
    let height = usize::from(inner.height);
    let hint: Vec<Line> = if view.asking {
        let question = format!(
            "y/n: re-read {} from GitHub, dropping its cached months?",
            view.key.period.label()
        );
        wrap(&question, width, 2)
            .into_iter()
            .map(Line::from)
            .collect()
    } else {
        wrap(if view.rate { RATE_HINT } else { HINT }, width, 2)
            .into_iter()
            .map(|line| Line::styled(line, dim()))
            .collect()
    };
    let room = height.saturating_sub(2 + 1 + hint.len());
    let plot = match app.health.get(&view.key) {
        Some(Reading::Ready { pulls, .. }) => plot(app, view, pulls, width),
        _ => Plot::default(),
    };
    app.health_plot = u16::try_from(plot.columns).unwrap_or(u16::MAX);
    let app: &App = app;
    let body = match app.health.get(&view.key) {
        None => loading(app, READING, None, width, room),
        Some(Reading::Loading {
            done,
            total,
            waiting,
        }) => {
            let label = if *waiting { WAITING } else { READING };
            let count = (*done > 0).then_some((*done, *total));
            loading(app, label, count, width, room)
        }
        Some(Reading::Failed(failure)) => wrap(&format!("could not read: {failure}"), width, room)
            .into_iter()
            .map(|line| Line::styled(line, Style::default().fg(Color::Red)))
            .collect(),
        Some(Reading::Ready { pulls, at }) => chart(app, view, pulls, &plot, *at, width, room),
    };
    let mut lines = vec![periods(view.key.period, width), Line::default()];
    lines.extend(body);
    lines.resize(height.saturating_sub(hint.len()), Line::default());
    lines.extend(hint);
    frame.render_widget(Clear, popup);
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

fn periods(active: Period, width: usize) -> Line<'static> {
    let names: Vec<String> = Period::ALL
        .iter()
        .map(|period| period.label().to_string())
        .collect();
    let at = Period::ALL
        .iter()
        .position(|period| *period == active)
        .unwrap_or_default();
    tab_line(&names, at, width, |_| false)
}

fn loading(
    app: &App,
    reading: &str,
    progress: Option<(usize, usize)>,
    width: usize,
    room: usize,
) -> Vec<Line<'static>> {
    let label = match progress {
        Some((done, total)) => format!("{reading} {done}/{total}"),
        None => reading.to_string(),
    };
    let cells = SWEEP_CELLS.min(width).max(1);
    let millis = app
        .now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let centre = usize::try_from(millis / SWEEP_STEP_MS).unwrap_or_default() % cells;
    let mut bar = vec![Span::raw(" ".repeat(width.saturating_sub(cells) / 2))];
    bar.extend((0..cells).map(|cell| match cell.abs_diff(centre) {
        0 => Span::styled("█", Style::default().fg(ACCENT)),
        1 => Span::styled("▓", Style::default().fg(ACCENT)),
        2 => Span::styled("▒", Style::default().fg(ACCENT)),
        _ => Span::styled("░", dim()),
    }));
    let label = truncate(&label, width);
    let centred = Line::from(vec![
        Span::raw(" ".repeat(width.saturating_sub(display_width(&label)) / 2)),
        Span::raw(label),
    ]);
    let top = room.saturating_sub(3) / 2;
    let mut lines = vec![Line::default(); top];
    lines.push(Line::from(bar));
    lines.push(Line::default());
    lines.push(centred);
    lines
}

fn chart(
    app: &App,
    view: &HealthView,
    pulls: &[Pull],
    plot: &Plot,
    at: SystemTime,
    width: usize,
    room: usize,
) -> Vec<Line<'static>> {
    let offset = app.utc_offset_secs;
    let (from, to) = app.health_span(view);
    let shown = totals(pulls, from, to);
    let numbers = tree(&shown, width);
    let scope = match app.health_bar(view) {
        Some(_) => format!(
            "{} · {} kicked",
            bar_name(view, app, from, to),
            bar_value(&shown, view.rate)
        ),
        None => format!("{} · read at {}", view.key.period.label(), read_at(app, at)),
    };
    let mut tail = vec![
        Line::default(),
        Line::styled(truncate(&scope, width), dim()),
    ];
    tail.extend(numbers);
    let chart = if plot.bars.is_empty() {
        0
    } else {
        TITLED_CHART
    };
    let mut heading = insights_heading(app.config.ui.icons, width);
    for insight in insights(&shown, width) {
        if tail.len() + heading.len() + insight.len() + 1 + chart <= room {
            tail.append(&mut heading);
            tail.extend(insight);
        }
    }
    let chart_room = room.saturating_sub(tail.len() + 1);
    let mut lines = Vec::new();
    let counts = &plot.bars;
    let top = top(counts, view.rate);
    let label_width = plot.label;
    let titled = chart_room >= TITLED_CHART;
    let rows = match chart_room
        .saturating_sub(2 + usize::from(titled))
        .min(MAX_PLOT_ROWS)
    {
        rows if rows >= 4 && top.is_multiple_of(2) => rows - rows % 2,
        rows => rows,
    };
    let step = app
        .health_step(&view.key)
        .unwrap_or(Duration::from_secs(3600));
    if counts.is_empty() || rows == 0 {
        let why = if counts.is_empty() {
            "too narrow for the chart"
        } else {
            "too short for the chart"
        };
        if room > tail.len() {
            lines.push(Line::styled(why, dim()));
        }
    } else {
        if titled {
            lines.push(Line::raw(truncate(&title(view.rate, step), width)));
        }
        let slot = (plot.columns / counts.len()).max(1);
        let thick = if slot >= 2 { slot - 1 } else { 1 };
        for row in 0..rows {
            let level = rows - 1 - row;
            let tick = tick_at(row, rows, top);
            let mut spans = vec![Span::raw(match tick {
                Some(value) => format!("{value:>label_width$} ┤"),
                None => format!("{:label_width$} │", ""),
            })];
            let mut cells = String::new();
            for bar in counts {
                let eighths = height_in_eighths(bar.value(view.rate), top, rows);
                let filled = eighths.saturating_sub(level * 8).min(8);
                let glyph = EIGHTHS[filled];
                cells.push_str(&glyph.to_string().repeat(thick));
                cells.push_str(&" ".repeat(slot - thick));
            }
            spans.push(Span::styled(cells, Style::default().fg(KICKED)));
            lines.push(Line::from(spans));
        }
        let mut axis = vec![Span::raw(format!("{:>label_width$} ┼", 0))];
        for bar in 0..counts.len() {
            if app.health_bar(view) == Some(bar) {
                axis.push(Span::styled("▲", Style::default().fg(ACCENT)));
                axis.push(Span::raw("─".repeat(slot - 1)));
            } else {
                axis.push(Span::raw("─".repeat(slot)));
            }
        }
        lines.push(Line::from(axis));
        lines.push(Line::raw(dates(
            view,
            view.key.since + app.health_length(&view.key),
            offset,
            step,
            slot,
            label_width + 2,
            width,
        )));
    }
    lines.extend(tail);
    lines
}

fn title(rate: bool, step: Duration) -> String {
    let (noun, unit) = if rate {
        ("kick rate", " (%)")
    } else {
        ("kicked pull requests", "")
    };
    format!("{noun} per {}{unit}", step_words(step))
}

fn step_words(step: Duration) -> String {
    let hours = step.as_secs() / 3600;
    let (count, unit) = [(168, "week"), (24, "day"), (1, "hour")]
        .into_iter()
        .find(|(size, _)| hours.is_multiple_of(*size))
        .map_or((hours, "hour"), |(size, unit)| (hours / size, unit));
    match count {
        1 => unit.to_string(),
        _ => format!("{count} {unit}s"),
    }
}

#[derive(Default)]
struct Plot {
    columns: usize,
    label: usize,
    bars: Vec<Bar>,
}

#[derive(Clone, Copy, Default)]
struct Bar {
    kicked: u64,
    queued: u64,
}

impl Bar {
    fn value(self, rate: bool) -> Option<(u64, u64)> {
        match (rate, self.queued) {
            (false, _) => Some((self.kicked, 1)),
            (true, 0) => None,
            (true, queued) => Some((self.kicked * 100, queued)),
        }
    }
}

fn top(bars: &[Bar], rate: bool) -> u64 {
    bars.iter()
        .filter_map(|bar| bar.value(rate))
        .map(|(part, whole)| part.div_ceil(whole))
        .max()
        .map_or(if rate { 100 } else { 0 }, round_top)
        .max(1)
}

fn plot(app: &App, view: &HealthView, pulls: &[Pull], width: usize) -> Plot {
    let length = app.health_length(&view.key);
    let mut label = 1;
    loop {
        let columns = width.saturating_sub(label + 2);
        let bars = per_bar(view.key.since, length, pulls, step(length, columns));
        let needed = [false, true]
            .map(|rate| top(&bars, rate).to_string().len())
            .into_iter()
            .max()
            .unwrap_or(1);
        if bars.is_empty() || needed <= label {
            return Plot {
                columns,
                label,
                bars,
            };
        }
        label = needed;
    }
}

fn per_bar(
    since: SystemTime,
    length: Duration,
    pulls: &[Pull],
    step: Option<Duration>,
) -> Vec<Bar> {
    let Some(step) = step else {
        return Vec::new();
    };
    let mut bars = vec![Bar::default(); bars(length, step)];
    let bar_of = |at: SystemTime| {
        let offset = at.duration_since(since).ok().filter(|o| *o < length)?;
        usize::try_from(offset.as_secs() / step.as_secs().max(1)).ok()
    };
    for index in kicks_at(pulls).filter_map(bar_of) {
        if let Some(bar) = bars.get_mut(index) {
            bar.kicked += 1;
        }
    }
    for index in adds_at(pulls).filter_map(bar_of) {
        if let Some(bar) = bars.get_mut(index) {
            bar.queued += 1;
        }
    }
    bars
}

fn tree(totals: &Totals, width: usize) -> Vec<Line<'static>> {
    let percent = |count| totals.percent(count).unwrap_or_else(|| "–".to_string());
    let still = totals.still_queued > 0;
    let mut rows = vec![
        ("queued", totals.queued, String::new()),
        ("├ merged", totals.merged, percent(totals.merged)),
        (KICKED_ROW, totals.kicked, percent(totals.kicked)),
        (
            if still {
                "├ removed otherwise"
            } else {
                "└ removed otherwise"
            },
            totals.removed,
            percent(totals.removed),
        ),
    ];
    if still {
        rows.push((
            "└ still queued",
            totals.still_queued,
            percent(totals.still_queued),
        ));
    }
    let count = rows
        .iter()
        .map(|row| row.1.to_string().len())
        .max()
        .unwrap_or(0);
    let share = rows
        .iter()
        .map(|row| display_width(&row.2))
        .max()
        .unwrap_or(0);
    let label = rows
        .iter()
        .map(|row| display_width(row.0))
        .max()
        .unwrap_or(0)
        .min(width.saturating_sub(2 * GAP.len() + count + share))
        .max(1);
    rows.iter()
        .map(|(name, number, percent)| {
            let mut line = format!("{}{GAP}{number:>count$}", pad_right(name, label));
            if !percent.is_empty() {
                let pad = " ".repeat(share - display_width(percent));
                line.push_str(&format!("{GAP}{pad}{percent}"));
            }
            let line = truncate(&line, width);
            if *name == KICKED_ROW {
                Line::styled(line, Style::default().fg(KICKED))
            } else {
                Line::raw(line)
            }
        })
        .collect()
}

fn insights_heading(icons: Icons, width: usize) -> Vec<Line<'static>> {
    let bulb = match icons {
        Icons::Plain => '*',
        Icons::Nerd => '\u{f0eb}',
    };
    vec![
        Line::default(),
        Line::raw(truncate(&format!("{bulb} Insights"), width)),
    ]
}

fn insights(totals: &Totals, width: usize) -> Vec<Vec<Line<'static>>> {
    [flaky(totals.unchanged), skipped(totals.skipped)]
        .into_iter()
        .flatten()
        .map(|insight| {
            wrap(&insight, width.saturating_sub(2), usize::MAX)
                .into_iter()
                .map(|line| Line::raw(format!("  {line}")))
                .collect::<Vec<_>>()
        })
        .filter(|lines| !lines.is_empty())
        .collect()
}

fn flaky(unchanged: u64) -> Option<String> {
    match unchanged {
        0 => None,
        1 => Some(
            "1 kicked pull request merged unchanged: the checks that kicked it were likely flaky"
                .to_string(),
        ),
        _ => Some(format!(
            "{unchanged} kicked pull requests merged unchanged: the checks that kicked them were likely flaky"
        )),
    }
}

fn skipped(count: u64) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 pull request merged without going through the merge queue".to_string()),
        _ => Some(format!(
            "{count} pull requests merged without going through the merge queue"
        )),
    }
}

fn round_top(max: u64) -> u64 {
    let mut scale = 1;
    loop {
        for nice in [1, 2, 4, 6, 8] {
            if nice * scale >= max {
                return (nice * scale).max(1);
            }
        }
        scale *= 10;
    }
}

fn tick_at(row: usize, rows: usize, top: u64) -> Option<u64> {
    if row == 0 {
        return Some(top);
    }
    (top.is_multiple_of(2) && rows >= 3 && row == rows / 2 && rows.is_multiple_of(2))
        .then_some(top / 2)
}

fn height_in_eighths(value: Option<(u64, u64)>, top: u64, rows: usize) -> usize {
    let Some((part, whole)) = value.filter(|(part, _)| *part > 0) else {
        return 0;
    };
    let full = u64::try_from(rows * 8).unwrap_or(u64::MAX);
    let scale = whole * top.max(1);
    let eighths = (part * full + scale / 2) / scale;
    usize::try_from(eighths.max(1)).unwrap_or(rows * 8)
}

fn bar_value(totals: &Totals, rate: bool) -> String {
    match (rate, totals.queued) {
        (false, _) => totals.kicked.to_string(),
        (true, 0) => "–".to_string(),
        (true, queued) => match (totals.kicked * 100 + queued / 2) / queued {
            0 if totals.kicked > 0 => "<1%".to_string(),
            percent => format!("{percent}%"),
        },
    }
}

fn read_at(app: &App, at: SystemTime) -> String {
    let offset = app.utc_offset_secs;
    let read = local(at, offset);
    if read.date_naive() == local(app.now, offset).date_naive() {
        return clock(at, offset);
    }
    read.format("%a %b %-d %H:%M").to_string()
}

fn local(at: SystemTime, offset: i32) -> DateTime<FixedOffset> {
    let utc = DateTime::<Utc>::from(at);
    match FixedOffset::east_opt(offset) {
        Some(zone) => utc.with_timezone(&zone),
        None => utc.fixed_offset(),
    }
}

fn bar_name(view: &HealthView, app: &App, from: SystemTime, to: SystemTime) -> String {
    let offset = app.utc_offset_secs;
    let day = Duration::from_secs(86_400);
    let Some(step) = app.health_step(&view.key) else {
        return String::new();
    };
    if step < day {
        return format!(
            "{}–{}",
            local(from, offset).format("%b %-d %H:%M"),
            local(to, offset).format("%H:%M")
        );
    }
    let first = local(from, offset).date_naive();
    let last = local(to - Duration::from_secs(1), offset).date_naive();
    if first == last {
        return first.format("%a %b %-d").to_string();
    }
    format!("{}–{}", first.format("%b %-d"), last.format("%b %-d"))
}

fn firsts(since: DateTime<FixedOffset>) -> Vec<SystemTime> {
    let first = if since.day() == 1 {
        Some(since)
    } else {
        since
            .with_day(1)
            .and_then(|first| first.checked_add_months(Months::new(1)))
    };
    (0..4)
        .filter_map(|i| first?.checked_add_months(Months::new(i)))
        .map(SystemTime::from)
        .collect()
}

fn dates(
    view: &HealthView,
    end: SystemTime,
    offset: i32,
    step: Duration,
    slot: usize,
    lead: usize,
    width: usize,
) -> String {
    let since = local(view.key.since, offset);
    let months = |every: u32, count: u32| -> Vec<SystemTime> {
        (0..count)
            .filter_map(|i| since.checked_add_months(Months::new(every * i)))
            .map(SystemTime::from)
            .collect()
    };
    let every = |gap: Duration, count: u32| -> Vec<SystemTime> {
        (0..count).map(|i| view.key.since + gap * i).collect()
    };
    let (marks, format) = match view.key.period {
        Period::Today => (every(Duration::from_secs(6 * 3600), 4), "%H:%M"),
        Period::Week => (every(Duration::from_secs(2 * 86_400), 4), "%a %-d"),
        Period::Month => (every(Duration::from_secs(7 * 86_400), 5), "%b %-d"),
        Period::ThreeMonths => (firsts(since), "%b %-d"),
        Period::Year | Period::LastYear => (months(3, 4), "%b"),
    };
    let mut text = String::new();
    for at in marks {
        if at >= end {
            continue;
        }
        let bar = at
            .duration_since(view.key.since)
            .unwrap_or_default()
            .as_secs()
            / step.as_secs().max(1);
        let column = lead
            + usize::try_from(bar)
                .unwrap_or(usize::MAX)
                .saturating_mul(slot);
        let label = local(at, offset).format(format).to_string();
        let start = column.max(if text.is_empty() { 0 } else { text.len() + 1 });
        if start != column || start + label.len() > width {
            continue;
        }
        text.push_str(&" ".repeat(start - text.len()));
        text.push_str(&label);
    }
    text
}
