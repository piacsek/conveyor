use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};

use crate::model::health::{Pull, parse_page};
use crate::sources::failure::Failure;
use crate::sources::github::{Github, Variable};

pub const HEALTH_QUERY: &str = include_str!("queries/health.graphql");

const SEARCH_CAP: u64 = 1000;
const PAGE: u64 = 100;
const MAX_PAGES: usize = 10;
const SMALLEST_WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy)]
struct Window {
    from: SystemTime,
    to: Option<SystemTime>,
}

impl Window {
    fn query(&self, repo: &str, until: Option<SystemTime>) -> String {
        let updated = match self.to {
            None => format!(">={}", stamp(self.from)),
            Some(to) => format!("{}..{}", stamp(self.from), stamp(to)),
        };
        let created = until
            .map(|until| format!(" created:<={}", stamp(until)))
            .unwrap_or_default();
        format!("repo:{repo} is:pr updated:{updated}{created}")
    }

    fn split(&self, now: SystemTime) -> Option<(Window, Window)> {
        let end = self.to.unwrap_or(now);
        let span = end.duration_since(self.from).ok()?;
        if span < SMALLEST_WINDOW {
            return None;
        }
        let middle = self.from + Duration::from_secs(span.as_secs() / 2);
        Some((
            Window {
                from: middle,
                to: self.to,
            },
            Window {
                from: self.from,
                to: Some(middle),
            },
        ))
    }
}

fn stamp(at: SystemTime) -> String {
    DateTime::<Utc>::from(at)
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

pub fn fetch_health(
    gh: &impl Github,
    repo: &str,
    since: SystemTime,
    until: Option<SystemTime>,
    now: SystemTime,
    still_latest: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Option<Vec<Pull>>, Failure> {
    let mut unread = vec![Window {
        from: since,
        to: None,
    }];
    let mut pulls = BTreeMap::new();
    let mut done = 0;
    while let Some(window) = unread.pop() {
        let query = window.query(repo, until);
        let mut after: Option<String> = None;
        let mut pages = 0;
        loop {
            if !still_latest() {
                return Ok(None);
            }
            let mut vars = vec![("q", Variable::from(query.as_str()))];
            if let Some(cursor) = &after {
                vars.push(("after", Variable::from(cursor.as_str())));
            }
            let page = parse_page(&gh.graphql(HEALTH_QUERY, &vars)?)?;
            done += 1;
            pages += 1;
            if pages == 1
                && page.count > SEARCH_CAP
                && let Some((newer, older)) = window.split(now)
            {
                unread.push(older);
                unread.push(newer);
                progress(done, done + unread.len());
                break;
            }
            let owed = usize::try_from(page.count.div_ceil(PAGE))
                .unwrap_or(MAX_PAGES)
                .clamp(1, MAX_PAGES);
            let next = page.after.filter(|_| pages < MAX_PAGES);
            let left = if next.is_some() {
                owed.saturating_sub(pages).max(1)
            } else {
                0
            };
            pulls.extend(page.pulls.into_iter().map(|pull| (pull.number, pull)));
            progress(done, done + left + unread.len());
            match next {
                Some(cursor) => after = Some(cursor),
                None => break,
            }
        }
    }
    Ok(Some(pulls.into_values().collect()))
}
