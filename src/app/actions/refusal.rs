use super::WriteKind;
use crate::model::prs::StatusChange;

pub(super) fn github_message(failure: &crate::sources::failure::Failure) -> String {
    without_paths(&failure.to_string()).to_ascii_lowercase()
}

pub(super) fn github_words(failure: &crate::sources::failure::Failure) -> String {
    let message = failure.to_string();
    let first = message.lines().next().unwrap_or_default();
    let words = without_paths(first);
    words.strip_prefix("gh: ").unwrap_or(&words).to_string()
}

fn without_paths(message: &str) -> String {
    let mut text = String::new();
    let mut rest = message;
    while let Some((before, after)) = rest.split_once(" (") {
        text.push_str(before);
        let path = after.split_once(')').filter(|(inside, tail)| {
            !inside.is_empty()
                && inside
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                && (tail.is_empty() || tail.starts_with([',', '\n']))
        });
        match path {
            Some((_, tail)) => rest = tail,
            None => {
                text.push_str(" (");
                rest = after;
            }
        }
    }
    text.push_str(rest);
    text
}

pub(super) fn harmless(kind: &WriteKind, text: &str) -> Option<&'static str> {
    match kind {
        WriteKind::Status(_, StatusChange::Enqueue { .. })
            if text.contains("already") && text.contains("queue") =>
        {
            Some("is in the merge queue already")
        }
        _ => None,
    }
}

pub(super) fn refused(enqueue: bool) -> String {
    if enqueue {
        "it could not be added to the merge queue"
    } else {
        "its merge failed"
    }
    .to_string()
}
