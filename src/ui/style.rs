use ratatui::style::{Color, Modifier, Style};

use crate::config::Icons;
use crate::model::builds::BuildStatus;
use crate::model::deployed::Health;
use crate::model::prs::{CheckConclusion, CheckState};

pub(crate) const BAR: &str = "▌";

pub(crate) const CURSOR: &str = "▶";

pub(crate) const ACCENT: Color = Color::Cyan;

pub(crate) const INDENT: usize = 4;

pub(crate) fn dim() -> Style {
    Style::default().add_modifier(Modifier::DIM)
}

pub(crate) fn glyph(checks: CheckState) -> (char, Color) {
    match checks {
        CheckState::Success => ('✓', Color::Green),
        CheckState::Failure => ('✗', Color::Red),
        CheckState::Pending => ('●', Color::Yellow),
        CheckState::None => ('○', Color::DarkGray),
        CheckState::Unknown => ('?', Color::DarkGray),
    }
}

pub(crate) fn pr_glyph(icons: Icons, is_draft: bool, queued: bool) -> (char, Color) {
    let (plain, nerd, color) = if is_draft {
        ('≈', '\u{f4dd}', Color::DarkGray)
    } else if queued {
        ('→', '\u{f4db}', Color::Yellow)
    } else {
        ('↑', '\u{f407}', Color::Green)
    };
    match icons {
        Icons::Plain => (plain, color),
        Icons::Nerd => (nerd, color),
    }
}

pub(crate) fn eye(icons: Icons) -> (char, Color) {
    match icons {
        Icons::Plain => ('◉', ACCENT),
        Icons::Nerd => ('\u{f441}', ACCENT),
    }
}

pub(crate) fn build_glyph(status: BuildStatus) -> (char, Color) {
    match status {
        BuildStatus::Success => ('✓', Color::Green),
        BuildStatus::Failure => ('✗', Color::Red),
        BuildStatus::Running => ('●', Color::Yellow),
        BuildStatus::Queued => ('○', Color::Yellow),
        BuildStatus::Cancelled => ('⊘', Color::DarkGray),
        BuildStatus::Unknown => ('?', Color::DarkGray),
    }
}

pub(crate) fn conclusion_glyph(conclusion: CheckConclusion) -> (char, Color) {
    match conclusion {
        CheckConclusion::Success => ('✓', Color::Green),
        CheckConclusion::Failure => ('✗', Color::Red),
        CheckConclusion::Pending => ('●', Color::Yellow),
        CheckConclusion::Skipped => ('-', Color::DarkGray),
        CheckConclusion::Unknown => ('?', Color::DarkGray),
    }
}

pub(crate) fn status_word(status: BuildStatus) -> &'static str {
    match status {
        BuildStatus::Success => "success",
        BuildStatus::Failure => "failure",
        BuildStatus::Running => "running",
        BuildStatus::Queued => "queued",
        BuildStatus::Cancelled => "cancelled",
        BuildStatus::Unknown => "?",
    }
}

pub(crate) fn check_word(checks: CheckState) -> &'static str {
    match checks {
        CheckState::Success => "success",
        CheckState::Failure => "failure",
        CheckState::Pending => "pending",
        CheckState::None => "none",
        CheckState::Unknown => "?",
    }
}

pub(crate) fn sha8(sha: &str) -> String {
    sha.chars().take(8).collect()
}

pub(crate) fn health_icon(health: &Health) -> Option<(char, Color)> {
    match health {
        Health::Warning(_) => Some(('⚠', Color::Yellow)),
        Health::Alert(_) => Some(('‼', Color::Red)),
        Health::Unread => Some(('?', Color::DarkGray)),
        Health::Healthy | Health::Unknown => None,
    }
}
