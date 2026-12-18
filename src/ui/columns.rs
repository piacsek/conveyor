use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};

use crate::app::{App, Column, Failure, Row, Stage, StageView, Write};
use crate::config::Icons;
use crate::model::usage::ReplicaSetUsage;
use crate::text::{cells, display_width, short_repo, take_width, truncate};
use crate::ui::card::{chosen, quiet};
use crate::ui::help::{column_name, custom_title};
use crate::ui::link::link;
use crate::ui::rows::{Position, PrIcons, build_row, deployed_row, pr_row, queue_row};
use crate::ui::style::{ACCENT, INDENT, dim};

type Pull = Option<(u64, String)>;

fn titled<T: Row>(base: &str, column: &Column<T>, marks: usize, counted: Option<usize>) -> String {
    let marks = match marks {
        0 => String::new(),
        marks => format!(" !{marks}"),
    };
    let warning = if column.error.is_some() { " ⚠" } else { "" };
    let Some(total) = counted.filter(|_| !column.is_loading()) else {
        return format!("{base}{marks}{warning}");
    };
    if column.filter.is_some() {
        format!(
            "{base} ({}/{}){marks}{warning}",
            column.visible().len(),
            column.all().len()
        )
    } else {
        format!("{base} ({total}){marks}{warning}")
    }
}

fn column_title(app: &App, stage: Stage, inner: usize) -> String {
    let title = bare_title(app, stage);
    match app.config.ui.icons {
        Icons::Nerd if display_width(&title) + 2 <= inner => {
            format!("{} {title}", title_icon(stage))
        }
        _ => title,
    }
}

fn title_icon(stage: Stage) -> char {
    match stage {
        Stage::Prs => '\u{f47f}',
        Stage::Queue => '\u{f238}',
        Stage::Builds => '\u{f487}',
        Stage::Deployed => '\u{f0c2}',
    }
}

pub(crate) fn bare_title(app: &App, stage: Stage) -> String {
    let marks = app.failure_count(stage);
    match stage {
        Stage::Prs => titled(
            column_name(stage, &app.config.ui.titles),
            app.prs.column(),
            marks,
            Some(app.prs.total()),
        ),
        Stage::Queue => titled(
            &named(
                app,
                stage,
                "Queue",
                app.queue.repo().map(short_repo).or(tab_name(&app.queue)),
            ),
            app.queue.column(),
            marks,
            (!app.queue.absent()).then(|| app.queue.column().all().len()),
        ),
        Stage::Builds => titled(
            &named(
                app,
                stage,
                "Main",
                app.builds
                    .active()
                    .repo
                    .as_deref()
                    .map(short_repo)
                    .or(tab_name(&app.builds)),
            ),
            &app.builds.active().column,
            marks,
            Some(app.builds.active().column.all().len()),
        ),
        Stage::Deployed => titled(
            &named(
                app,
                stage,
                "Deployed",
                app.deployed
                    .active()
                    .system
                    .as_deref()
                    .or(tab_name(&app.deployed)),
            ),
            &app.deployed.active().column,
            marks,
            Some(app.deployed.active().column.all().len()),
        ),
    }
}

fn tab_name(view: &dyn StageView) -> Option<&str> {
    view.tab_names()
        .get(view.active_tab())
        .map(String::as_str)
        .filter(|name| !name.is_empty())
}

fn named(app: &App, stage: Stage, short: &str, suffix: Option<&str>) -> String {
    let titles = &app.config.ui.titles;
    match suffix {
        Some(suffix) => format!("{} {suffix}", custom_title(stage, titles).unwrap_or(short)),
        None => column_name(stage, titles).to_string(),
    }
}

fn column_block(app: &App, stage: Stage, titled: bool, width: u16) -> Block<'static> {
    let block = if stage == app.focus {
        Block::bordered().border_style(Style::default().fg(ACCENT))
    } else {
        Block::bordered()
    };
    if !titled {
        return block;
    }
    let style = if stage == app.focus {
        Style::default()
            .fg(Color::Reset)
            .add_modifier(Modifier::BOLD)
    } else {
        dim()
    };
    let block = block.title(Span::styled(
        column_title(app, stage, usize::from(width.saturating_sub(2))),
        style,
    ));
    match app.selected_pulls().len() {
        0 => block,
        _ if stage != Stage::Prs => block,
        count => block.title_top(
            Line::from(Span::styled(format!("{count} selected"), style)).right_aligned(),
        ),
    }
}

pub(crate) fn draw_column(
    frame: &mut Frame,
    app: &mut App,
    stage: Stage,
    area: Rect,
    titled: bool,
) {
    let block = column_block(app, stage, titled, area.width);
    let view = app.stage(stage);
    let (area, block) = match tab_bar(view, area.width) {
        Some(bar) => {
            frame.render_widget(block, area);
            let line = Rect::new(area.x + 1, area.y + 1, area.width.saturating_sub(2), 1)
                .intersection(area);
            frame.render_widget(Paragraph::new(bar), line);
            let below = Rect::new(
                area.x,
                area.y.saturating_add(2),
                area.width,
                area.height.saturating_sub(2),
            )
            .intersection(area);
            let sides = Block::bordered().borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM);
            (below, sides)
        }
        None => (area, block),
    };
    let focused = stage == app.focus;
    let now = app.now;
    let jobs = std::mem::take(&mut app.jobs);
    let repo = app.builds.active().repo.clone();
    let no_builds = format!("no builds on {}", app.builds.active().branch);
    let linked = !app.demo;
    let icons = app.config.ui.icons;
    let zen = app.zen;
    let look = |card: Vec<Line<'static>>| if zen { quiet(card) } else { card };
    match stage {
        Stage::Prs => {
            let spinner = app.spinner();
            let busy: Vec<Option<String>> = app
                .prs
                .column()
                .visible()
                .iter()
                .map(|pr| app.write_on(Stage::Prs, pr.key()).map(Write::word))
                .collect();
            let watched: Vec<bool> = app
                .prs
                .column()
                .visible()
                .iter()
                .map(|pr| app.watching(pr.key()))
                .collect();
            let failures = marks(app, Stage::Prs, app.prs.column());
            let picked = app.selected_pulls();
            let loading = loading_line(app);
            let last = app.prs.column().visible().len().saturating_sub(1);
            draw_list(
                frame,
                app.prs.column_mut(),
                area,
                block,
                focused,
                "no open pull requests",
                |i, pr, on, w| {
                    let word = busy.get(i).cloned().flatten();
                    let busy = word.as_deref().map(|word| (spinner, word));
                    let pull = linked.then(|| (pr.number, pr.url.clone()));
                    let failure = failures.get(i).and_then(Option::as_ref);
                    let icons = PrIcons {
                        set: icons,
                        watched: watched.get(i).copied().unwrap_or(false),
                    };
                    let mut card = look(pr_row(pr, icons, busy, failure, now, on, w));
                    if picked.contains(&pr.key()) {
                        card = chosen(card, on);
                    }
                    if let Some(text) = loading.as_deref().filter(|_| i == last) {
                        card.push(Line::from(vec![
                            Span::raw(" ".repeat(INDENT)),
                            Span::styled(truncate(text, w.saturating_sub(INDENT)), dim()),
                        ]));
                    }
                    (card, pull)
                },
            )
        }
        Stage::Queue if app.queue.absent() => frame.render_widget(
            Paragraph::new(Span::styled("no merge queue", dim())).block(block),
            area,
        ),
        Stage::Queue => {
            let spinner = app.spinner();
            let busy: Vec<Option<String>> = app
                .queue
                .column()
                .visible()
                .iter()
                .map(|entry| app.write_on(Stage::Queue, entry.key()).map(Write::word))
                .collect();
            let failures = marks(app, Stage::Queue, app.queue.column());
            draw_list(
                frame,
                app.queue.column_mut(),
                area,
                block,
                focused,
                "queue empty",
                |i, entry, on, w| {
                    let jobs = entry.run.as_ref().and_then(|run| jobs.get(&run.id));
                    let word = busy.get(i).cloned().flatten();
                    let busy = word.as_deref().map(|word| (spinner, word));
                    let failure = failures.get(i).and_then(Option::as_ref);
                    let pull = linked.then(|| (entry.number, entry.url.clone()));
                    (
                        look(queue_row(entry, jobs, busy, failure, now, on, w)),
                        pull,
                    )
                },
            )
        }
        Stage::Builds => {
            let failures = marks(app, Stage::Builds, &app.builds.active().column);
            draw_list(
                frame,
                app.builds.column_mut(),
                area,
                block,
                focused,
                &no_builds,
                |i, build, on, w| {
                    let failure = failures.get(i).and_then(Option::as_ref);
                    let pull = build.pull_request(repo.as_deref()).filter(|_| linked);
                    (
                        look(build_row(
                            build,
                            jobs.get(&build.id),
                            failure,
                            now,
                            (on, zen),
                            w,
                        )),
                        pull,
                    )
                },
            )
        }
        Stage::Deployed
            if app.deployed.active().column.is_loading()
                && app.deployed.active().column.error.is_none()
                && !app.deploy_configured() =>
        {
            frame.render_widget(
                Paragraph::new("no [[repo.deploy]] configured").block(block),
                area,
            )
        }
        Stage::Deployed => {
            let deploy_branch = app.context().deploy_builds().branch.clone();
            let context = app.context();
            let all = app.deployed.active().column.all();
            let positions: Vec<Position> = app
                .deployed
                .active()
                .column
                .visible()
                .iter()
                .map(|row| {
                    let behind = context.behind_main(row);
                    let before = all
                        .iter()
                        .position(|other| other.key() == row.key())
                        .and_then(|at| at.checked_sub(1))
                        .and_then(|at| all.get(at))
                        .filter(|before| before.error.is_none());
                    let gap = before.and_then(|before| {
                        let gap = behind?.checked_sub(context.behind_main(before)?)?;
                        (gap > 0).then(|| (gap, before.env.clone()))
                    });
                    Position {
                        behind,
                        since: context.missing_since(row),
                        gap,
                    }
                })
                .collect();
            let spinner = app.spinner();
            let busy: Vec<Option<String>> = app
                .deployed
                .active()
                .column
                .visible()
                .iter()
                .map(|row| app.write_on(Stage::Deployed, row.key()).map(Write::word))
                .collect();
            let failures = marks(app, Stage::Deployed, &app.deployed.active().column);
            let shown = app.deployed.active_tab();
            let hots: Vec<Option<ReplicaSetUsage>> = app
                .deployed
                .active()
                .column
                .visible()
                .iter()
                .map(|row| app.hot_on(shown, row).cloned())
                .collect();
            draw_list(
                frame,
                app.deployed.column_mut(),
                area,
                block,
                focused,
                "no environments",
                |i, row, on, w| {
                    let pull = row
                        .pull
                        .as_ref()
                        .map(|pull| (pull.number, pull.url.clone()))
                        .filter(|_| linked);
                    let position = positions.get(i).cloned().unwrap_or_default();
                    let word = busy.get(i).cloned().flatten();
                    let busy = word.as_deref().map(|word| (spinner, word));
                    let failure = failures.get(i).and_then(Option::as_ref);
                    let hot = hots.get(i).cloned().flatten();
                    (
                        look(deployed_row(
                            row,
                            (&position, &deploy_branch),
                            (busy, failure),
                            (hot.as_ref(), icons),
                            now,
                            on,
                            w,
                        )),
                        pull,
                    )
                },
            )
        }
    }
    app.jobs = jobs;
}

fn loading_line(app: &App) -> Option<String> {
    if !app.prs.loading() {
        return None;
    }
    let limit = app
        .config
        .prs
        .tabs()
        .get(app.prs.active_tab())
        .and_then(|tab| tab.limit)
        .unwrap_or(app.config.prs.limit);
    let loaded = app.prs.column().all().len();
    let total = app.prs.total();
    Some(format!(
        "loading {}–{} of {total}…",
        loaded + 1,
        (loaded + limit).min(total)
    ))
}

fn tab_bar(view: &dyn StageView, width: u16) -> Option<Line<'static>> {
    let names = view.tab_names();
    if names.len() < 2 {
        return None;
    }
    Some(tab_line(
        names,
        view.active_tab(),
        usize::from(width.saturating_sub(2)),
        |i| view.tab_struck(i),
    ))
}

pub(crate) fn tab_line(
    names: &[String],
    active: usize,
    width: usize,
    struck: impl Fn(usize) -> bool,
) -> Line<'static> {
    const SEPARATOR: &str = " │ ";
    const MORE: &str = "…";
    let gap = display_width(SEPARATOR);
    let last = names.len().saturating_sub(1);
    let widths: Vec<usize> = names.iter().map(|name| display_width(name)).collect();
    let span = |from: usize, to: usize| widths[from..=to].iter().sum::<usize>() + (to - from) * gap;
    let lead = |start: usize| {
        if start > 0 {
            display_width(MORE) + gap
        } else {
            0
        }
    };
    let tail = if active < last {
        gap + display_width(MORE)
    } else {
        0
    };
    let start = if span(0, last) <= width {
        0
    } else {
        (0..active)
            .find(|&start| lead(start) + span(start, active) + tail <= width)
            .unwrap_or(active)
    };
    let mut parts: Vec<(String, Style)> = Vec::new();
    if start > 0 {
        parts.push((MORE.to_string(), dim()));
        parts.push((SEPARATOR.to_string(), Style::default()));
    }
    for (i, name) in names.iter().enumerate().skip(start) {
        if i > start {
            parts.push((SEPARATOR.to_string(), Style::default()));
        }
        let style = if i == active {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            dim()
        };
        let style = if struck(i) {
            style.add_modifier(Modifier::CROSSED_OUT)
        } else {
            style
        };
        parts.push((name.clone(), style));
    }
    let total: usize = parts.iter().map(|(text, _)| display_width(text)).sum();
    let reserve = if total <= width {
        0
    } else {
        display_width(MORE)
    };
    let mut used = 0;
    let mut spans = Vec::new();
    for (text, style) in parts {
        let count = display_width(&text);
        if used + count + reserve <= width {
            used += count;
            spans.push(Span::styled(text, style));
        } else if style.add_modifier.contains(Modifier::REVERSED) && used + count <= width {
            spans.push(Span::styled(text, style));
            break;
        } else {
            let cut = take_width(&text, width.saturating_sub(used + reserve));
            spans.push(Span::styled(format!("{cut}{MORE}"), style));
            break;
        }
    }
    Line::from(spans)
}

fn marks<T: Row>(app: &App, stage: Stage, column: &Column<T>) -> Vec<Option<Failure>> {
    column
        .visible()
        .iter()
        .map(|row| app.failure_on(stage, row.key()).cloned())
        .collect()
}

fn draw_list<T: Row>(
    frame: &mut Frame,
    column: &mut Column<T>,
    area: Rect,
    block: Block<'static>,
    focused: bool,
    empty: &str,
    row: impl Fn(usize, &T, bool, usize) -> (Vec<Line<'static>>, Pull),
) {
    if column.is_loading() {
        let body = column
            .error
            .as_ref()
            .map_or_else(|| "fetching…".to_string(), ToString::to_string);
        frame.render_widget(Paragraph::new(body).block(block), area);
        return;
    }
    if column.all().is_empty() {
        frame.render_widget(Paragraph::new(empty.to_string()).block(block), area);
        return;
    }
    let visible = column.visible();
    if visible.is_empty() {
        let query = column.filter.clone().unwrap_or_default();
        frame.render_widget(
            Paragraph::new(format!("no matches for /{query}")).block(block),
            area,
        );
        return;
    }
    let width = usize::from(area.width.saturating_sub(2));
    let selected = column.list.selected().filter(|_| focused);
    let (cards, pulls): (Vec<Vec<Line<'static>>>, Vec<Pull>) = visible
        .iter()
        .enumerate()
        .map(|(i, item)| row(i, item, Some(i) == selected, width))
        .unzip();
    let heights: Vec<u16> = cards.iter().map(|card| cells(card.len())).collect();
    let inner = block.inner(area);
    let items: Vec<ListItem> = cards
        .into_iter()
        .map(|card| ListItem::new(Text::from(card)))
        .collect();
    let list = List::new(items).block(block);
    frame.render_stateful_widget(list, area, &mut column.list);
    let mut top = inner.y;
    for (height, pull) in heights.into_iter().zip(pulls).skip(column.list.offset()) {
        if top >= inner.bottom() {
            break;
        }
        if let Some((number, url)) = pull {
            let card = Rect::new(inner.x, top, inner.width, height).intersection(inner);
            link(frame.buffer_mut(), card, number, &url);
        }
        top = top.saturating_add(height);
    }
}
