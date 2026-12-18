use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub const FOLLOW_UP: Duration = Duration::from_secs(10);

use ratatui::crossterm::event::KeyEvent;

use crate::config::Config;
use crate::model::jobs::Job;
use crate::model::prs::{BranchUpdate, PrState};

mod actions;
mod browser;
mod column;
mod compare;
mod health;
mod hot;
mod jobs;
mod keymap;
mod memory;
mod navigation;
mod run;
mod selection;
mod stages;
mod usage;

pub use actions::{
    BatchLine, BatchMenu, CheckoutTarget, Choice, Failure, Handoff, K9sTarget, MemoryTarget, Menu,
    MergeTarget, Offer, Pending, Rerun, StatusTarget, SyncTarget, TshTarget, UpdateTarget, Watch,
    WatchTarget, Write, WriteKind,
};
pub use browser::OPEN_DEBOUNCE;
pub use column::{Column, ColumnState, Listing, Navigable, Order, Row, pull_key};
pub use compare::{CompareAsk, CompareKey, Compared};
pub use health::{HealthAsked, HealthKey, HealthView, News, Reading};
pub use hot::HotAsk;
pub use jobs::{JobsState, LogState};
pub use memory::{MEMORY_EVERY, MemoryAsk, MemoryRead, MemoryView};
pub use run::run;
pub use stages::{
    BuildsStage, Context, DeployedStage, PrsStage, QueueStage, Rows, Stage, StageView,
};
pub use usage::{UsageAsk, UsageView};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Key(KeyEvent),
    Fetching(Stage, usize),
    Data(Stage, usize, Result<Rows, crate::sources::failure::Failure>),
    Jobs(u64, Result<Vec<Job>, crate::sources::failure::Failure>),
    /// The tail of one job's failed-step log, keyed by job id.
    Log(u64, Result<Vec<String>, crate::sources::failure::Failure>),
    Merged(MergeTarget, Result<(), crate::sources::failure::Failure>),
    Rerun(Vec<(u64, Result<(), crate::sources::failure::Failure>)>),
    BranchUpdated(
        UpdateTarget,
        Result<BranchUpdate, crate::sources::failure::Failure>,
    ),
    StatusChanged(StatusTarget, Result<(), crate::sources::failure::Failure>),
    CheckedOut(CheckoutTarget, Result<(), crate::sources::failure::Failure>),
    Synced(SyncTarget, Result<(), crate::sources::failure::Failure>),
    Compared(
        CompareAsk,
        Result<crate::model::deployed::Comparison, crate::sources::failure::Failure>,
    ),
    PrState {
        repo: String,
        number: u64,
        result: Result<PrState, crate::sources::failure::Failure>,
    },
    Health(HealthKey, News),
    Memory(
        MemoryAsk,
        Result<Vec<crate::model::memory::PodMemory>, crate::sources::failure::Failure>,
    ),
    Usage(
        UsageAsk,
        Result<Vec<crate::model::usage::PodUsage>, crate::sources::failure::Failure>,
    ),
    Hot(
        HotAsk,
        Result<Vec<crate::model::usage::ReplicaSetUsage>, crate::sources::failure::Failure>,
    ),
    Tick(SystemTime),
    Resize,
    Resumed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    Quit,
    Open(String),
    Copy(String),
    Refresh(Stage),
    RefreshEach(&'static [Stage]),
    Log {
        repo: String,
        run_id: u64,
        job_id: u64,
    },
    Rerun {
        repo: String,
        run_ids: Vec<u64>,
    },
    Merge(MergeTarget),
    UpdateBranch(UpdateTarget),
    ChangeStatus(StatusTarget),
    Checkout(CheckoutTarget),
    HandOver(Handoff),
    Sync(SyncTarget),
    Health(HealthKey),
    RereadHealth(HealthKey),
    Memory(MemoryAsk),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Refresh(Stage, usize),
    RefreshOnce(Stage, usize),
    MorePrs(usize),
    Jobs {
        repo: String,
        run_id: u64,
    },
    Log {
        repo: String,
        run_id: u64,
        job_id: u64,
    },
    Rerun {
        repo: String,
        run_ids: Vec<u64>,
    },
    Merge(MergeTarget),
    UpdateBranch(UpdateTarget),
    ChangeStatus(StatusTarget),
    Checkout(CheckoutTarget),
    Sync(SyncTarget),
    Compare(CompareAsk),
    PrState {
        repo: String,
        number: u64,
    },
    Health(HealthKey),
    RereadHealth(HealthKey),
    Memory(MemoryAsk),
    Usage(UsageAsk),
    Hot(HotAsk),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    Filter(String),
    Help,
    Changelog,
    Confirm(Pending),
    Manage(Menu),
    Batch(BatchMenu),
    Health(HealthView),
    Memory(MemoryView),
}

pub struct App {
    pub prs: PrsStage,
    pub queue: QueueStage,
    pub builds: BuildsStage,
    pub deployed: DeployedStage,
    pub focus: Stage,
    pub mode: Mode,
    pub config: Config,
    pub now: SystemTime,
    pub utc_offset_secs: i32,
    pub notice: Option<String>,
    pub demo: bool,
    pub follow_up: Option<SystemTime>,
    pub merge_landing: Vec<(u64, usize, bool)>,
    pub details: bool,
    pub details_scroll: u16,
    pub details_page: u16,
    pub changelog: &'static str,
    pub changelog_scroll: u16,
    pub changelog_page: u16,
    pub help_scroll: u16,
    pub help_overflows: bool,
    pub zoom: bool,
    pub zen: bool,
    pub jobs: HashMap<u64, JobsState>,
    /// Failed-step log tails by job id, and whether the pane shows one for the selected run.
    pub logs: HashMap<u64, LogState>,
    pub log_open: bool,
    /// The log pane's scroll; `u16::MAX` means "the end", clamped at draw like the details.
    pub log_scroll: u16,
    pub log_page: u16,
    /// The live filter applied to every column; `Mode::Filter` means it is being edited.
    pub query: Option<String>,
    pub health: HashMap<HealthKey, Reading>,
    pub health_plot: u16,
    pub health_latest: Arc<Mutex<Option<HealthKey>>>,
    pub health_asked: Arc<HealthAsked>,
    pub memory_latest: Arc<Mutex<Option<u64>>>,
    memory_serial: u64,
    pub usage: Option<UsageView>,
    pub usage_latest: Arc<Mutex<Option<u64>>>,
    usage_serial: u64,
    hot: HashMap<(usize, u64), Vec<crate::model::usage::ReplicaSetUsage>>,
    hot_asked: HashSet<(usize, u64)>,
    writes: Vec<Write>,
    watches: Vec<Watch>,
    compares: HashMap<CompareKey, Compared>,
    compares_paused_until: Option<SystemTime>,
    outbox: Vec<Request>,
    failures: Vec<Failure>,
    pending_g: bool,
    selection: Option<selection::Selection>,
    batch: Option<actions::Batch>,
    last_open: Option<(String, SystemTime)>,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self::at(crate::events::now(), config)
    }

    pub fn at(now: SystemTime, config: Config) -> Self {
        Self {
            prs: PrsStage::new(config.prs.tabs().into_iter().map(|tab| tab.name).collect()),
            queue: QueueStage::new(repo_tabs(&config)),
            builds: BuildsStage::new(repo_tabs(&config)),
            deployed: DeployedStage::new(
                config
                    .deploys()
                    .map(|(_, deploy)| deploy.system.clone())
                    .collect(),
            ),
            focus: Stage::Prs,
            mode: Mode::Normal,
            config,
            now,
            utc_offset_secs: 0,
            notice: None,
            demo: false,
            follow_up: None,
            merge_landing: Vec::new(),
            details: false,
            details_scroll: 0,
            details_page: 0,
            changelog: crate::changelog::CHANGELOG,
            changelog_scroll: 0,
            changelog_page: 0,
            help_scroll: 0,
            help_overflows: false,
            zoom: false,
            zen: false,
            jobs: HashMap::new(),
            logs: HashMap::new(),
            log_open: false,
            log_scroll: u16::MAX,
            log_page: 0,
            query: None,
            health: HashMap::new(),
            health_plot: 0,
            health_latest: Arc::default(),
            health_asked: Arc::default(),
            memory_latest: Arc::default(),
            memory_serial: 0,
            usage: None,
            usage_latest: Arc::default(),
            usage_serial: 0,
            hot: HashMap::new(),
            hot_asked: HashSet::new(),
            writes: Vec::new(),
            watches: Vec::new(),
            compares: HashMap::new(),
            compares_paused_until: None,
            outbox: Vec::new(),
            failures: Vec::new(),
            pending_g: false,
            selection: None,
            batch: None,
            last_open: None,
        }
    }

    pub fn deploy_configured(&self) -> bool {
        self.config.repo.iter().any(|repo| !repo.deploy.is_empty())
    }

    fn follow_up_prs(&mut self) {
        self.follow_up = Some(self.now + FOLLOW_UP);
    }

    pub fn follow_up_due(&mut self) -> bool {
        let due = self.follow_up.is_some_and(|at| self.now >= at);
        if due {
            self.follow_up = None;
        }
        due
    }
}

fn repo_tabs(config: &Config) -> Vec<String> {
    if config.repo.is_empty() {
        return vec![String::new()];
    }
    config
        .repo
        .iter()
        .map(|repo| crate::text::short_repo(&repo.name).to_string())
        .collect()
}
