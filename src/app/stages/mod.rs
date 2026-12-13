use std::collections::HashMap;
use std::time::SystemTime;

use crate::config::{Config, Repo};
use crate::model::builds::{Build, Builds};
use crate::model::deployed::{Comparison, Deployed, Deployment};
use crate::model::prs::Prs;
use crate::model::queue::Queue;
use crate::sources::failure::Failure;

use super::{App, CompareKey, Compared, Listing, Menu, Watch};

mod builds;
mod deployed;
mod prs;
mod queue;

pub use builds::{BuildsStage, BuildsTab};
pub use deployed::DeployedStage;
pub use prs::PrsStage;
pub use queue::QueueStage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Prs,
    Queue,
    Builds,
    Deployed,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Prs, Stage::Queue, Stage::Builds, Stage::Deployed];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn at(index: usize) -> Stage {
        Self::ALL[index.rem_euclid(Self::ALL.len())]
    }

    pub fn next(self) -> Stage {
        Self::at(self.index() + 1)
    }

    pub fn previous(self) -> Stage {
        Self::at(self.index() + Self::ALL.len() - 1)
    }

    pub fn pull_group(self) -> &'static [Stage] {
        match self {
            Stage::Prs | Stage::Queue => &[Stage::Prs, Stage::Queue],
            Stage::Builds => &[Stage::Builds],
            Stage::Deployed => &[Stage::Deployed],
        }
    }

    pub fn tab_group(self) -> &'static [Stage] {
        match self {
            Stage::Prs => &[Stage::Prs],
            Stage::Queue | Stage::Builds => &[Stage::Queue, Stage::Builds],
            Stage::Deployed => &[Stage::Deployed],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rows {
    Prs(Prs),
    Queue(Queue),
    Builds(Builds),
    Deployed(Deployed),
}

impl Rows {
    fn partial(&self) -> bool {
        matches!(self, Rows::Prs(prs) if prs.failure.is_some())
    }

    pub fn stage(&self) -> Stage {
        match self {
            Rows::Prs(_) => Stage::Prs,
            Rows::Queue(_) => Stage::Queue,
            Rows::Builds(_) => Stage::Builds,
            Rows::Deployed(_) => Stage::Deployed,
        }
    }
}

pub struct Context<'a> {
    pub config: &'a Config,
    pub builds: &'a BuildsStage,
    pub merge_landing: &'a [(u64, usize, bool)],
    pub watches: &'a [Watch],
    pub deploy: Option<&'a Repo>,
    pub compares: &'a HashMap<CompareKey, Compared>,
}

impl<'a> Context<'a> {
    pub fn builds_tab(&self) -> usize {
        self.deploy
            .and_then(|deploy| {
                self.config
                    .repo
                    .iter()
                    .position(|repo| std::ptr::eq(repo, deploy))
            })
            .unwrap_or(0)
    }

    pub fn deploy_builds(&self) -> &'a BuildsTab {
        self.builds.tab(self.builds_tab())
    }

    pub fn main_build(&self, sha: &str) -> Option<&Build> {
        self.deploy_builds()
            .column
            .all()
            .iter()
            .find(|build| build.sha == sha)
    }

    pub fn watching(&self, key: u64) -> bool {
        self.watches.iter().any(|watch| watch.target.key() == key)
    }

    pub fn landing(&self, key: u64) -> bool {
        self.merge_landing
            .iter()
            .any(|(landing, _, _)| *landing == key)
    }

    pub fn position(&self, sha: &str) -> Option<usize> {
        self.deploy_builds()
            .column
            .all()
            .iter()
            .position(|build| build.sha == sha)
    }

    pub fn listed_behind(&self, row: &Deployment) -> Option<usize> {
        self.position(row.sha.as_ref()?)
    }

    pub fn behind_main(&self, row: &Deployment) -> Option<usize> {
        self.listed_behind(row)
            .or_else(|| self.compared(row).map(|(behind, _)| behind))
    }

    pub fn missing_since(&self, row: &Deployment) -> Option<SystemTime> {
        match self.listed_behind(row) {
            Some(behind) => {
                self.deploy_builds()
                    .column
                    .all()
                    .get(behind.checked_sub(1)?)?
                    .created_at
            }
            None => self.compared(row)?.1,
        }
    }

    fn compared(&self, row: &Deployment) -> Option<(usize, Option<SystemTime>)> {
        let answer = self
            .compares
            .get(&self.compare_key(row)?)?
            .answer
            .as_ref()?;
        match answer.comparison {
            Comparison::Behind { by, since } => Some((self.position(&answer.anchor)? + by, since)),
            Comparison::Newer | Comparison::OffBranch | Comparison::TooFar => None,
        }
    }

    pub fn compare_key(&self, row: &Deployment) -> Option<CompareKey> {
        if self.listed_behind(row).is_some() || self.deploy_builds().column.all().is_empty() {
            return None;
        }
        Some((self.builds_tab(), row.sha.clone()?))
    }

    pub fn deploy_repo(&self) -> Option<String> {
        self.deploy
            .map(|repo| repo.name.clone())
            .or_else(|| self.deploy_builds().repo.clone())
    }
}

pub trait StageView {
    fn listing(&self) -> &dyn Listing;

    fn listing_mut(&mut self) -> &mut dyn Listing;

    fn receive(&mut self, tab: usize, rows: Rows, now: SystemTime);

    fn listing_in_mut(&mut self, tab: usize) -> Option<&mut dyn Listing> {
        if tab == 0 {
            Some(self.listing_mut())
        } else {
            None
        }
    }

    fn error(&self) -> Option<&str> {
        self.listing().error()
    }

    fn holds(&self, key: u64) -> bool {
        self.listing().holds(key)
    }

    fn tab_names(&self) -> &[String] {
        &[]
    }

    fn active_tab(&self) -> usize {
        0
    }

    fn select_tab(&mut self, _: usize) {}

    fn tab_struck(&self, _: usize) -> bool {
        false
    }

    fn pull_target(&self) -> Result<(u64, String), String>;

    fn build_url(&self, context: &Context) -> Result<String, String>;

    fn selected_run(&self) -> Option<&Build> {
        None
    }

    fn runs(&self) -> Vec<&Build> {
        Vec::new()
    }

    fn runs_in(&self, _: usize) -> Vec<&Build> {
        self.runs()
    }

    fn menu(&self, context: &Context) -> Result<Menu, String>;

    fn changed(&self) -> String {
        "the pull request changed; press S again".to_string()
    }
}

impl App {
    pub fn stage(&self, stage: Stage) -> &dyn StageView {
        match stage {
            Stage::Prs => &self.prs,
            Stage::Queue => &self.queue,
            Stage::Builds => &self.builds,
            Stage::Deployed => &self.deployed,
        }
    }

    pub fn stage_mut(&mut self, stage: Stage) -> &mut dyn StageView {
        match stage {
            Stage::Prs => &mut self.prs,
            Stage::Queue => &mut self.queue,
            Stage::Builds => &mut self.builds,
            Stage::Deployed => &mut self.deployed,
        }
    }

    pub fn context(&self) -> Context<'_> {
        self.context_in(self.deployed.active_tab())
    }

    pub(super) fn context_in(&self, tab: usize) -> Context<'_> {
        Context {
            config: &self.config,
            builds: &self.builds,
            merge_landing: &self.merge_landing,
            watches: &self.watches,
            deploy: self.config.deploys().nth(tab).map(|(repo, _)| repo),
            compares: &self.compares,
        }
    }

    pub fn receive(&mut self, stage: Stage, tab: usize, data: Result<Rows, Failure>) {
        if stage == Stage::Prs {
            self.merge_landing
                .retain(|(_, landed_in, started)| *landed_in != tab || !started);
        }
        let selected = self.selected_key();
        self.receive_rows(stage, tab, data);
        if self.selected_key() != selected {
            self.reset_scroll();
        }
    }

    pub(super) fn selected_key(&self) -> Option<u64> {
        self.stage(self.focus).listing().selected_key()
    }

    fn receive_rows(&mut self, stage: Stage, tab: usize, data: Result<Rows, Failure>) {
        match data {
            Ok(rows) if rows.stage() == stage => {
                let now = self.now;
                let partial = rows.partial();
                self.stage_mut(stage).receive(tab, rows, now);
                self.age_jobs(stage, tab);
                if !partial {
                    self.prune_failures(stage);
                }
                if stage == Stage::Prs {
                    self.judge_watches(tab);
                }
                if stage == Stage::Deployed {
                    self.forget_failed_compares(tab);
                }
                self.ask_compares();
            }
            Ok(_) => {}
            Err(failure) => {
                if stage == Stage::Prs {
                    self.prs.forget_ask(tab);
                }
                if let Some(listing) = self.stage_mut(stage).listing_in_mut(tab) {
                    listing.fail(failure);
                }
            }
        }
    }

    pub fn fetching(&mut self, stage: Stage, tab: usize) {
        if stage == Stage::Prs {
            for (_, landed_in, started) in &mut self.merge_landing {
                *started |= *landed_in == tab;
            }
        }
        if let Some(listing) = self.stage_mut(stage).listing_in_mut(tab) {
            listing.set_refreshing(true);
        }
    }

    pub fn any_refreshing(&self) -> bool {
        Stage::ALL
            .into_iter()
            .any(|stage| self.stage(stage).listing().is_refreshing())
    }

    pub fn spinner(&self) -> char {
        const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
        if self.zen {
            return FRAMES[0];
        }
        let millis = self
            .now
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        FRAMES[(millis / 100 % FRAMES.len() as u128) as usize]
    }
}
