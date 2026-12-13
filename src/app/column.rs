use std::time::SystemTime;

use ratatui::widgets::ListState;

use crate::model::builds::Build;
use crate::model::deployed::Deployment;
use crate::model::prs::PullRequest;
use crate::model::queue::QueueEntry;
use crate::sources::failure::Failure;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    AsFetched,
    ByRankAscending,
    ByRankDescending,
}

pub trait Row: Clone {
    const ORDER: Order = Order::AsFetched;

    fn key(&self) -> u64;

    fn rank(&self) -> u64 {
        0
    }

    fn matches(&self, query: &str) -> bool;
}

pub fn pull_key(repo: &str, number: u64) -> u64 {
    hashed(&(repo, number))
}

pub(crate) fn deployment_key(env: &str, target: &str) -> u64 {
    hashed(&(env, target))
}

fn hashed(value: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::hash::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

impl Row for PullRequest {
    const ORDER: Order = Order::ByRankAscending;

    fn key(&self) -> u64 {
        pull_key(&self.repo, self.number)
    }

    fn rank(&self) -> u64 {
        match (self.queue_position, self.is_draft) {
            (Some(position), _) => position,
            (None, false) => u64::MAX - 1,
            (None, true) => u64::MAX,
        }
    }

    fn matches(&self, query: &str) -> bool {
        [
            format!("#{}", self.number),
            self.title.to_lowercase(),
            self.repo.to_lowercase(),
        ]
        .iter()
        .any(|text| text.contains(query))
    }
}

impl Row for QueueEntry {
    const ORDER: Order = Order::ByRankAscending;

    fn key(&self) -> u64 {
        pull_key(&self.repo, self.number)
    }

    fn rank(&self) -> u64 {
        self.position
    }

    fn matches(&self, query: &str) -> bool {
        [
            format!("#{}", self.number),
            self.title.to_lowercase(),
            self.author.to_lowercase(),
        ]
        .iter()
        .any(|text| text.contains(query))
    }
}

impl Row for Build {
    const ORDER: Order = Order::ByRankDescending;

    fn key(&self) -> u64 {
        self.id
    }

    fn rank(&self) -> u64 {
        self.run_number
    }

    fn matches(&self, query: &str) -> bool {
        let pull = self.pull.as_ref();
        [
            self.pr_number
                .or(pull.map(|p| p.number))
                .map(|n| format!("#{n}"))
                .unwrap_or_default(),
            self.title.to_lowercase(),
            pull.map(|p| p.author.to_lowercase()).unwrap_or_default(),
            self.sha.clone(),
        ]
        .iter()
        .any(|text| text.contains(query))
    }
}

impl Row for Deployment {
    fn key(&self) -> u64 {
        deployment_key(&self.env, &self.target)
    }

    fn matches(&self, query: &str) -> bool {
        let pull = self.pull.as_ref();
        [
            self.env.to_lowercase(),
            pull.map(|p| format!("#{}", p.number)).unwrap_or_default(),
            pull.map(|p| p.title.to_lowercase()).unwrap_or_default(),
            pull.map(|p| p.author.to_lowercase()).unwrap_or_default(),
            self.sha.clone().unwrap_or_default(),
        ]
        .iter()
        .any(|text| text.contains(query))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ColumnState<T> {
    #[default]
    Loading,
    Ready {
        rows: Vec<T>,
        fetched_at: SystemTime,
    },
}

impl<T> ColumnState<T> {
    pub fn into_rows(self) -> Vec<T> {
        match self {
            ColumnState::Ready { rows, .. } => rows,
            ColumnState::Loading => Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Column<T> {
    pub state: ColumnState<T>,
    pub error: Option<Failure>,
    pub refreshing: bool,
    pub list: ListState,
    pub filter: Option<String>,
}

impl<T> Default for Column<T> {
    fn default() -> Self {
        Self {
            state: ColumnState::Loading,
            error: None,
            refreshing: false,
            list: ListState::default().with_selected(Some(0)),
            filter: None,
        }
    }
}

impl<T: Row> Column<T> {
    pub fn all(&self) -> &[T] {
        match &self.state {
            ColumnState::Ready { rows, .. } => rows,
            ColumnState::Loading => &[],
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.state, ColumnState::Loading)
    }

    pub fn fetched_at(&self) -> Option<SystemTime> {
        match &self.state {
            ColumnState::Ready { fetched_at, .. } => Some(*fetched_at),
            ColumnState::Loading => None,
        }
    }

    pub fn visible(&self) -> Vec<&T> {
        let query = self.filter.clone().unwrap_or_default().to_lowercase();
        self.all()
            .iter()
            .filter(|row| row.matches(&query))
            .collect()
    }

    pub fn selected(&self) -> Option<&T> {
        self.list
            .selected()
            .and_then(|i| self.visible().get(i).copied())
    }

    pub fn receive(&mut self, rows: Vec<T>, now: SystemTime) {
        self.receive_keeping(rows, now, |_| false);
    }

    pub fn receive_keeping(&mut self, rows: Vec<T>, now: SystemTime, keep: impl Fn(&T) -> bool) {
        let selected = self.selected().map(Row::key);
        let current = std::mem::take(&mut self.state).into_rows();
        let mut rows = merge_keeping_order(current, rows, keep);
        match T::ORDER {
            Order::AsFetched => {}
            Order::ByRankAscending => rows.sort_by_key(Row::rank),
            Order::ByRankDescending => rows.sort_by_key(|row| std::cmp::Reverse(row.rank())),
        }
        self.state = ColumnState::Ready {
            rows,
            fetched_at: now,
        };
        self.error = None;
        self.refreshing = false;
        self.reselect(selected);
    }

    pub fn clear_filter(&mut self) {
        let selected = self.selected().map(Row::key);
        self.filter = None;
        self.reselect(selected);
    }

    fn reselect(&mut self, key: Option<u64>) {
        let index = key
            .and_then(|key| self.visible().iter().position(|row| row.key() == key))
            .unwrap_or(0);
        self.list.select(Some(index));
    }

    pub fn fail(&mut self, failure: Failure) {
        self.error = Some(failure);
        self.refreshing = false;
    }

    fn select_next(&mut self) {
        let last = self.visible().len().saturating_sub(1);
        let next = self.list.selected().map_or(0, |i| (i + 1).min(last));
        self.list.select(Some(next));
    }

    fn select_last(&mut self) {
        self.list.select(self.visible().len().checked_sub(1));
    }

    fn select_index(&mut self, index: usize) {
        if index < self.visible().len() {
            self.list.select(Some(index));
        }
    }
}

fn merge_keeping_order<T: Row>(
    current: Vec<T>,
    fresh: Vec<T>,
    keep: impl Fn(&T) -> bool,
) -> Vec<T> {
    let mut fresh = fresh;
    let mut merged: Vec<T> = current
        .into_iter()
        .filter_map(
            |old| match fresh.iter().position(|new| new.key() == old.key()) {
                Some(index) => Some(fresh.remove(index)),
                None => keep(&old).then_some(old),
            },
        )
        .collect();
    merged.extend(fresh);
    merged
}

pub trait Navigable {
    fn next(&mut self);
    fn previous(&mut self);
    fn first(&mut self);
    fn last(&mut self);
    fn select_index_clamped(&mut self, index: usize);
}

impl<T: Row> Navigable for Column<T> {
    fn next(&mut self) {
        self.select_next();
    }

    fn previous(&mut self) {
        self.list.select_previous();
    }

    fn first(&mut self) {
        self.list.select_first();
    }

    fn last(&mut self) {
        self.select_last();
    }

    fn select_index_clamped(&mut self, index: usize) {
        if index == 0 {
            self.list.select_first();
        } else {
            self.select_index(index);
        }
    }
}

pub trait Listing: Navigable {
    fn error(&self) -> Option<&str>;
    fn fetched_at(&self) -> Option<SystemTime>;
    fn counts(&self) -> (usize, usize);
    fn selected_key(&self) -> Option<u64>;
    fn holds(&self, key: u64) -> bool;
    fn is_refreshing(&self) -> bool;
    fn set_refreshing(&mut self, refreshing: bool);
    fn set_filter(&mut self, filter: Option<String>);
    fn clear_filter(&mut self);
    fn fail(&mut self, failure: Failure);
}

impl<T: Row> Listing for Column<T> {
    fn error(&self) -> Option<&str> {
        self.error.as_ref().map(Failure::message)
    }

    fn fetched_at(&self) -> Option<SystemTime> {
        Column::fetched_at(self)
    }

    fn counts(&self) -> (usize, usize) {
        (self.visible().len(), self.all().len())
    }

    fn selected_key(&self) -> Option<u64> {
        self.selected().map(Row::key)
    }

    fn holds(&self, key: u64) -> bool {
        self.all().iter().any(|row| row.key() == key)
    }

    fn is_refreshing(&self) -> bool {
        self.refreshing
    }

    fn set_refreshing(&mut self, refreshing: bool) {
        self.refreshing = refreshing;
    }

    fn set_filter(&mut self, filter: Option<String>) {
        self.filter = filter;
    }

    fn clear_filter(&mut self) {
        Column::clear_filter(self);
    }

    fn fail(&mut self, failure: Failure) {
        Column::fail(self, failure);
    }
}
