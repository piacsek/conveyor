use std::time::SystemTime;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::app::{Failure, JobsState};
use crate::config::Icons;
use crate::model::builds::{Build, BuildStatus};
use crate::model::deployed::{Deployment, Health};
use crate::model::jobs::Job;
use crate::model::prs::{Check, CheckConclusion, MergeState, PullRequest, ReviewDecision};
use crate::model::queue::QueueEntry;
use crate::model::usage::ReplicaSetUsage;
use crate::text::{age, display_width, duration, short_repo, truncate, wrap};
use crate::ui::card::{card, dimmed, meta};
use crate::ui::style::{
    INDENT, build_glyph, check_word, conclusion_glyph, dim, eye, glyph, health_icon, pr_glyph,
    sha8, status_word,
};
use crate::ui::usage::warnings;

const DEPLOYED_TITLE_LINES: usize = 2;
const LOGIN_LINES: usize = 3;
const NAMED_CHECKS: usize = 2;
const WARNING_GAP: &str = "   ";

pub(crate) fn build_label(build: &Build) -> (String, String) {
    match (&build.pull, build.pr_number) {
        (Some(pull), _) => (format!("#{}", pull.number), pull.author.clone()),
        (None, Some(number)) => (format!("#{number}"), build.actor.clone()),
        (None, None) => (format!("run {}", build.run_number), build.actor.clone()),
    }
}

pub(crate) struct PrIcons {
    pub(crate) set: Icons,
    pub(crate) watched: bool,
}

pub(crate) fn pr_row(
    pr: &PullRequest,
    icons: PrIcons,
    busy: Option<(char, &str)>,
    failure: Option<&Failure>,
    now: SystemTime,
    selected: bool,
    width: usize,
) -> Vec<Line<'static>> {
    let age = pr.updated_at.map(|at| age(at, now)).unwrap_or_default();
    let right = match pr.queue_position {
        Some(position) => format!("⇥{position} {age}"),
        None => age,
    };
    let parts = [
        busy.map(|(_, word)| word.to_string()).unwrap_or_default(),
        short_repo(&pr.repo).to_string(),
        if pr.auto_merge {
            "auto-merge".to_string()
        } else {
            String::new()
        },
        pr.head_ref.clone(),
        match pr.review {
            ReviewDecision::None => String::new(),
            review => review.to_string(),
        },
        if pr.additions + pr.deletions > 0 {
            format!("+{} −{}", pr.additions, pr.deletions)
        } else {
            String::new()
        },
    ];
    card(
        selected,
        busy.map_or_else(|| glyph(pr.checks), |(spinner, _)| (spinner, Color::Yellow)),
        std::iter::once(pr_glyph(
            icons.set,
            pr.is_draft,
            pr.queue_position.is_some(),
        ))
        .chain(icons.watched.then(|| eye(icons.set)))
        .collect(),
        format!("#{} {}", pr.number, pr.title),
        dimmed(right),
        failure_line(failure, width)
            .into_iter()
            .chain([meta(&parts, width), pr_checks(pr, width)])
            .collect(),
        width,
    )
}

fn failure_line(failure: Option<&Failure>, width: usize) -> Option<Vec<Span<'static>>> {
    failure.map(|failure| {
        vec![Span::styled(
            truncate(&failure.line(), width.saturating_sub(INDENT)),
            Style::default().fg(Color::Red),
        )]
    })
}

fn pr_checks(pr: &PullRequest, width: usize) -> Vec<Span<'static>> {
    let unhappy: Vec<&Check> = pr
        .checks_failures_first()
        .into_iter()
        .filter(|check| {
            !matches!(
                check.conclusion,
                CheckConclusion::Success | CheckConclusion::Skipped
            )
        })
        .collect();
    if unhappy.is_empty() {
        let text = match pr.merge_state {
            MergeState::Unknown => format!("checks: {}", check_word(pr.checks)),
            state => format!("merge: {state}"),
        };
        return meta(&[text], width);
    }
    let mut spans = Vec::new();
    let mut room = width.saturating_sub(INDENT);
    let mut named = 0;
    for check in unhappy.iter().take(NAMED_CHECKS) {
        let separator = usize::from(named > 0);
        let count = count_width(unhappy.len() - named - 1);
        let Some(fit) = room.checked_sub(separator + count) else {
            break;
        };
        let name = if named == 0 {
            truncate(&check.name, fit.saturating_sub(2))
        } else {
            check.name.clone()
        };
        let (glyph, color) = conclusion_glyph(check.conclusion);
        let text = format!("{glyph} {name}");
        let used = display_width(&text);
        if used > fit {
            break;
        }
        if separator == 1 {
            spans.push(Span::styled(" ", dim()));
        }
        spans.push(Span::styled(text, Style::default().fg(color)));
        room -= separator + used;
        named += 1;
    }
    if let Some(worst) = unhappy.get(named) {
        if named > 0 {
            spans.push(Span::styled(" ", dim()));
        }
        spans.push(Span::styled(
            format!("+{}", unhappy.len() - named),
            Style::default().fg(conclusion_glyph(worst.conclusion).1),
        ));
    }
    spans
}

fn count_width(hidden: usize) -> usize {
    match hidden {
        0 => 0,
        hidden => 2 + hidden.to_string().len(),
    }
}

pub(crate) fn queue_row(
    entry: &QueueEntry,
    jobs: Option<&JobsState>,
    busy: Option<(char, &str)>,
    failure: Option<&Failure>,
    now: SystemTime,
    selected: bool,
    width: usize,
) -> Vec<Line<'static>> {
    let right = match entry.eta {
        Some(eta) => duration(eta),
        None => entry.state.to_string(),
    };
    let parts = [
        busy.map(|(_, word)| word.to_string()).unwrap_or_default(),
        entry.author.clone(),
        format!("position {}", entry.position),
        entry
            .enqueued_at
            .map(|at| format!("enqueued {} ago", age(at, now)))
            .unwrap_or_default(),
    ];
    let mut flags = Vec::new();
    if entry.solo {
        flags.push("solo".to_string());
    }
    if entry.jump {
        flags.push("jump".to_string());
    }
    let run = match &entry.run {
        Some(run) => format!("run {} · {}", run.run_number, status_word(run.status)),
        None => "no merge-group run yet".to_string(),
    };
    let below = [run, flags.join(" "), sha8(&entry.head_sha)];
    let mut lines: Vec<_> = failure_line(failure, width)
        .into_iter()
        .chain([meta(&parts, width), meta(&below, width)])
        .collect();
    if let Some(run) = &entry.run {
        lines.extend(failed_job(run, jobs, width));
    }
    card(
        selected,
        match (busy, &entry.run) {
            (Some((spinner, _)), _) => (spinner, Color::Yellow),
            (None, Some(run)) => build_glyph(run.status),
            (None, None) => glyph(entry.checks),
        },
        Vec::new(),
        format!("#{} {}", entry.number, entry.title),
        dimmed(right),
        lines,
        width,
    )
}

pub(crate) fn build_row(
    build: &Build,
    jobs: Option<&JobsState>,
    failure: Option<&Failure>,
    now: SystemTime,
    (selected, zen): (bool, bool),
    width: usize,
) -> Vec<Line<'static>> {
    let (label, who) = build_label(build);
    let title = build
        .pull
        .as_ref()
        .map(|p| p.title.clone())
        .unwrap_or_else(|| build.title.clone());
    let label = match zen && !title.trim().is_empty() {
        true => format!("{label} {title}"),
        false => label,
    };
    let took = build
        .duration()
        .or_else(|| build.elapsed(now))
        .map(duration)
        .unwrap_or_default();
    let parts = [
        who,
        format!("run {}", build.run_number),
        took,
        status_word(build.status).to_string(),
    ];
    let emphasis = match selected {
        true => Style::default().add_modifier(Modifier::BOLD),
        false => Style::default(),
    };
    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    if !title.trim().is_empty() {
        lines.push(vec![Span::styled(
            truncate(&title, width.saturating_sub(INDENT)),
            emphasis,
        )]);
    }
    lines.extend(failure_line(failure, width));
    lines.push(meta(&parts, width));
    lines.push(build_jobs(build, jobs, width));
    card(
        selected,
        build_glyph(build.status),
        Vec::new(),
        label,
        dimmed(build.started_at.map(|at| age(at, now)).unwrap_or_default()),
        lines,
        width,
    )
}

fn failed_job(run: &Build, jobs: Option<&JobsState>, width: usize) -> Option<Vec<Span<'static>>> {
    let jobs = jobs.filter(|_| !cancelled(run))?.known()?;
    let failed = jobs.iter().find(|job| job.status == BuildStatus::Failure)?;
    Some(job_span(failed, width))
}

fn job_span(job: &Job, width: usize) -> Vec<Span<'static>> {
    let (glyph, color) = build_glyph(job.status);
    let step = job
        .failed_step
        .as_ref()
        .map(|step| format!(" · {step}"))
        .unwrap_or_default();
    vec![Span::styled(
        truncate(
            &format!("{glyph} {}{step}", job.name),
            width.saturating_sub(INDENT),
        ),
        Style::default().fg(color),
    )]
}

fn cancelled(build: &Build) -> bool {
    build.status == BuildStatus::Cancelled
}

fn build_jobs(build: &Build, jobs: Option<&JobsState>, width: usize) -> Vec<Span<'static>> {
    match jobs.filter(|_| !cancelled(build)) {
        Some(JobsState::Ready(jobs) | JobsState::Stale(jobs) | JobsState::Refreshing(jobs)) => {
            let worst = jobs
                .iter()
                .find(|job| job.status == BuildStatus::Failure)
                .or_else(|| jobs.iter().find(|job| !job.status.is_settled()));
            match worst {
                Some(job) => job_span(job, width),
                None if jobs.is_empty() => meta(&[sha8(&build.sha)], width),
                None => meta(&[format!("{} jobs ok", jobs.len())], width),
            }
        }
        Some(JobsState::Failed(message)) => meta(&[format!("jobs: {message}")], width),
        Some(JobsState::Loading) => meta(&["jobs: loading…".to_string()], width),
        None => meta(&[sha8(&build.sha)], width),
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Position {
    pub behind: Option<usize>,
    pub since: Option<SystemTime>,
    pub gap: Option<(usize, String)>,
}

pub(crate) fn deployed_row(
    row: &Deployment,
    (position, branch): (&Position, &str),
    (busy, failure): (Option<(char, &str)>, Option<&Failure>),
    (hot, set): (Option<&ReplicaSetUsage>, Icons),
    now: SystemTime,
    selected: bool,
    width: usize,
) -> Vec<Line<'static>> {
    let rolling = row
        .rollout
        .as_ref()
        .and_then(|rollout| rollout.rolling_out(&row.pods));
    let glyph = match (busy, &row.error, rolling, position.behind) {
        (Some((spinner, _)), _, _, _) => (spinner, Color::Yellow),
        (None, Some(_), _, _) => ('✗', Color::Red),
        (None, None, Some(_), _) | (None, None, None, Some(1..)) => ('◐', Color::Yellow),
        (None, None, None, Some(0)) => ('✓', Color::Green),
        (None, None, None, None) => ('○', Color::DarkGray),
    };
    let icons: Vec<(char, Color)> = health_icon(&row.health).into_iter().collect();
    let room = width.saturating_sub(INDENT + 2 * icons.len() + display_width(&row.env) + 1);
    let (markers, fallback) = match rolling {
        Some(progress) => rolling_markers(progress),
        None => markers(position, branch, now),
    };
    let right = fit(&markers, fallback, &warnings(hot, set), room);
    let mut below: Vec<Vec<Span<'static>>> = failure_line(failure, width).into_iter().collect();
    if let Some((_, word)) = busy {
        below.push(meta(&[word.to_string()], width));
    }
    if let Some(pull) = &row.pull {
        below.extend(
            wrap(
                &format!("#{} {}", pull.number, pull.title),
                width.saturating_sub(INDENT),
                DEPLOYED_TITLE_LINES,
            )
            .into_iter()
            .map(|line| vec![Span::styled(line, dim())]),
        );
        below.push(meta(std::slice::from_ref(&pull.author), width));
    }
    if let Some(error) = &row.error {
        below.push(vec![Span::styled(
            truncate(error.message(), width.saturating_sub(INDENT)),
            dim().fg(Color::Red),
        )]);
    }
    if let Some(login) = login_again(row) {
        below.extend(
            wrap(&login, width.saturating_sub(INDENT), LOGIN_LINES)
                .into_iter()
                .map(|line| vec![Span::raw(line)]),
        );
    }
    if let Some((reason, color)) = health_reason(&row.health) {
        below.push(vec![Span::styled(
            truncate(reason, width.saturating_sub(INDENT)),
            Style::default().fg(color),
        )]);
    }
    if let Some(error) = &row.pods_error {
        below.push(vec![Span::styled(
            truncate(
                &format!("pods not read: {error}"),
                width.saturating_sub(INDENT),
            ),
            dim(),
        )]);
    }
    if let Some(sha) = &row.sha {
        below.push(meta(
            &[
                sha8(sha),
                row.fetched_at
                    .map(|at| format!("read {} ago", age(at, now)))
                    .unwrap_or_default(),
            ],
            width,
        ));
    }
    if below.is_empty() {
        below.push(meta(&["unknown".to_string()], width));
    }
    card(selected, glyph, icons, row.env.clone(), right, below, width)
}

pub(crate) fn login_again(row: &Deployment) -> Option<String> {
    row.kube_cluster()
        .filter(|_| row.logged_out())
        .map(|cluster| format!("logged out? tsh kube login {cluster}"))
}

fn markers(position: &Position, branch: &str, now: SystemTime) -> (Vec<String>, String) {
    let behind = match position.behind {
        Some(0) => return (vec![format!("at {branch}")], format!("at {branch}")),
        Some(n) => format!("↓{n}"),
        None => return (vec![String::new()], String::new()),
    };
    let since = position.since.map(|since| age(since, now));
    let gap = position
        .gap
        .as_ref()
        .map(|(gap, env)| format!("↓{gap} {env}"));
    let full = [gap, Some(behind.clone()), since.clone()];
    let aged = [Some(behind.clone()), since];
    let joined = |parts: &[Option<String>]| {
        parts
            .iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ")
    };
    (vec![joined(&full), joined(&aged), behind.clone()], behind)
}

fn rolling_markers((updated, desired): (u64, u64)) -> (Vec<String>, String) {
    let counts = format!("{updated}/{desired}");
    (vec![format!("rolling out {counts}"), counts], String::new())
}

fn fit(
    markers: &[String],
    fallback: String,
    warnings: &[Vec<Span<'static>>],
    room: usize,
) -> Vec<Span<'static>> {
    let (last, wider) = markers.split_last().unwrap_or((&fallback, &[]));
    let fitting = wider
        .iter()
        .map(|marker| (marker, &warnings[0]))
        .chain(warnings.iter().map(|warning| (last, warning)))
        .find(|(marker, warning)| right_width(marker, warning) <= room);
    match fitting {
        Some((marker, warning)) => right_side(marker, warning),
        None => dimmed(fallback),
    }
}

fn right_width(marker: &str, warning: &[Span<'static>]) -> usize {
    let warned: usize = warning
        .iter()
        .map(|span| display_width(&span.content))
        .sum();
    let gap = if warned > 0 && !marker.is_empty() {
        WARNING_GAP.len()
    } else {
        0
    };
    warned + gap + display_width(marker)
}

fn right_side(marker: &str, warning: &[Span<'static>]) -> Vec<Span<'static>> {
    let mut spans = warning.to_vec();
    if !spans.is_empty() && !marker.is_empty() {
        spans.push(Span::raw(WARNING_GAP));
    }
    spans.extend(dimmed(marker.to_string()));
    spans
}

fn health_reason(health: &Health) -> Option<(&str, Color)> {
    match health {
        Health::Warning(reason) => Some((reason, Color::Yellow)),
        Health::Alert(reason) => Some((reason, Color::Red)),
        Health::Unread | Health::Healthy | Health::Unknown => None,
    }
}
