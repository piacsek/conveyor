#![allow(dead_code)]

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::app::{
    App, CheckoutTarget, CompareAsk, Handoff, HealthKey, Input, K9sTarget, MergeTarget, Request,
    Rows, Stage, StatusTarget, SyncTarget, UpdateTarget, run,
};
use conveyor::config::{Config, MergeMethod, UpdateMethod};
use conveyor::model::builds::{Build, BuildStatus, Builds, PullRef};
use conveyor::model::deployed::{Comparison, Condition, Deployed, Deployment, Waiting};
use conveyor::model::health::{Event, EventKind, Period};
use conveyor::model::jobs::Job;
use conveyor::model::prs::{CheckState, Prs, PullRequest, StatusChange};
use conveyor::model::queue::{Queue, QueueEntry, QueueState};
use conveyor::open::{Handover, Opener};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub const NOW: u64 = 1_800_000_000;

#[derive(Default)]
pub struct FakeOpener {
    opened: RefCell<Vec<String>>,
    copied: RefCell<Vec<String>>,
    handoffs: RefCell<Vec<Handoff>>,
    held: RefCell<Vec<bool>>,
    stays: RefCell<bool>,
    failure: RefCell<Option<String>>,
}

impl FakeOpener {
    pub fn opened(&self) -> Vec<String> {
        self.opened.borrow().clone()
    }

    pub fn copied(&self) -> Vec<String> {
        self.copied.borrow().clone()
    }

    pub fn handoffs(&self) -> Vec<Handoff> {
        self.handoffs.borrow().clone()
    }

    pub fn held_during_handoffs(&self) -> Vec<bool> {
        self.held.borrow().clone()
    }

    pub fn k9s_targets(&self) -> Vec<K9sTarget> {
        self.handoffs
            .borrow()
            .iter()
            .filter_map(|handoff| match handoff {
                Handoff::K9s(target) => Some(target.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn keep_the_terminal(&self) {
        *self.stays.borrow_mut() = true;
    }

    pub fn fail_next(&self, message: &str) {
        *self.failure.borrow_mut() = Some(message.to_string());
    }

    fn maybe_fail(&self) -> io::Result<()> {
        match self.failure.borrow_mut().take() {
            Some(message) => Err(io::Error::other(message)),
            None => Ok(()),
        }
    }
}

impl Opener for FakeOpener {
    fn open(&self, url: &str) -> io::Result<()> {
        self.maybe_fail()?;
        self.opened.borrow_mut().push(url.to_string());
        Ok(())
    }

    fn copy(&self, text: &str) -> io::Result<()> {
        self.maybe_fail()?;
        self.copied.borrow_mut().push(text.to_string());
        Ok(())
    }

    fn hand_over(&self, handoff: &Handoff) -> Handover {
        self.handoffs.borrow_mut().push(handoff.clone());
        self.held.borrow_mut().push(conveyor::sources::kube::held());
        Handover {
            left: !*self.stays.borrow(),
            result: self.maybe_fail(),
        }
    }
}

pub fn key(code: KeyCode) -> io::Result<Input> {
    Ok(Input::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

pub fn ctrl(c: char) -> io::Result<Input> {
    Ok(Input::Key(KeyEvent::new(
        KeyCode::Char(c),
        KeyModifiers::CONTROL,
    )))
}

pub fn prs(prs: Vec<PullRequest>) -> io::Result<Input> {
    prs_in(0, prs)
}

pub fn prs_in(tab: usize, prs: Vec<PullRequest>) -> io::Result<Input> {
    let total = prs.len();
    prs_paged(tab, prs, total, 1)
}

pub fn prs_partly(
    tab: usize,
    prs: Vec<PullRequest>,
    total: usize,
    pages: usize,
    message: &str,
) -> io::Result<Input> {
    Ok(Input::Data(
        Stage::Prs,
        tab,
        Ok(Rows::Prs(Prs {
            prs: on_pages(prs, pages),
            total,
            more: true,
            pages,
            failure: Some(message.to_string().into()),
        })),
    ))
}

pub fn prs_paged(
    tab: usize,
    prs: Vec<PullRequest>,
    total: usize,
    pages: usize,
) -> io::Result<Input> {
    let more = total > prs.len();
    Ok(Input::Data(
        Stage::Prs,
        tab,
        Ok(Rows::Prs(Prs {
            prs: on_pages(prs, pages),
            total,
            more,
            pages,
            failure: None,
        })),
    ))
}

pub fn queue(entries: Vec<QueueEntry>) -> io::Result<Input> {
    queue_in(0, "acme/webapp", entries)
}

pub fn queue_in(tab: usize, repo: &str, entries: Vec<QueueEntry>) -> io::Result<Input> {
    Ok(Input::Data(
        Stage::Queue,
        tab,
        Ok(Rows::Queue(Queue {
            repo: repo.to_string(),
            url: format!("https://github.com/{repo}/queue/main"),
            entries,
            ..Queue::default()
        })),
    ))
}

pub fn no_queue_in(tab: usize, repo: &str) -> io::Result<Input> {
    Ok(Input::Data(
        Stage::Queue,
        tab,
        Ok(Rows::Queue(Queue {
            repo: repo.to_string(),
            absent: true,
            ..Queue::default()
        })),
    ))
}

pub fn builds(builds: Vec<Build>) -> io::Result<Input> {
    builds_in(0, "acme/webapp", builds)
}

pub fn builds_in(tab: usize, repo: &str, builds: Vec<Build>) -> io::Result<Input> {
    Ok(Input::Data(
        Stage::Builds,
        tab,
        Ok(Rows::Builds(Builds {
            repo: repo.to_string(),
            branch: "main".to_string(),
            builds,
        })),
    ))
}

pub fn build(run_number: u64, status: BuildStatus, pr: Option<(u64, &str, &str)>) -> Build {
    let started = UNIX_EPOCH + Duration::from_secs(NOW - 2 * 3600);
    Build {
        id: 1000 + run_number,
        run_number,
        attempt: 1,
        status,
        sha: format!("{run_number:040x}"),
        title: pr
            .map(|(_, _, title)| title.to_string())
            .unwrap_or_else(|| format!("run {run_number}")),
        actor: "bot".to_string(),
        url: format!(
            "https://github.com/acme/webapp/actions/runs/{}",
            1000 + run_number
        ),
        created_at: Some(started),
        started_at: Some(started),
        finished_at: Some(started + Duration::from_secs(228)),
        pr_number: pr.map(|(number, _, _)| number),
        pull: pr.map(pull_ref),
    }
}

pub fn jobs(run_id: u64, jobs: Vec<Job>) -> io::Result<Input> {
    Ok(Input::Jobs(run_id, Ok(jobs)))
}

pub fn log(job_id: u64, lines: Vec<&str>) -> io::Result<Input> {
    Ok(Input::Log(
        job_id,
        Ok(lines.into_iter().map(str::to_string).collect()),
    ))
}

pub fn rerun_done(results: Vec<(u64, Result<(), &str>)>) -> io::Result<Input> {
    Ok(Input::Rerun(
        results
            .into_iter()
            .map(|(run_id, result)| (run_id, result.map_err(|err| err.to_string().into())))
            .collect(),
    ))
}

pub fn jobs_failed(run_id: u64, message: &str) -> io::Result<Input> {
    Ok(Input::Jobs(run_id, Err(message.to_string().into())))
}

pub fn job(id: u64, name: &str, status: BuildStatus, failed_step: Option<&str>) -> Job {
    let started = UNIX_EPOCH + Duration::from_secs(NOW - 3600);
    Job {
        id,
        name: name.to_string(),
        attempt: 1,
        status,
        started_at: Some(started),
        completed_at: Some(started + Duration::from_secs(19)),
        url: format!("https://github.com/acme/webapp/actions/runs/1025/job/{id}"),
        failed_step: failed_step.map(str::to_string),
    }
}

pub fn deployed(rows: Vec<Deployment>) -> io::Result<Input> {
    deployed_in(0, "api", rows)
}

pub fn deployed_in(tab: usize, system: &str, rows: Vec<Deployment>) -> io::Result<Input> {
    Ok(Input::Data(
        Stage::Deployed,
        tab,
        Ok(Rows::Deployed(Deployed {
            system: system.to_string(),
            rows,
        })),
    ))
}

pub fn deployment(env: &str, sha_seed: u64, pr: Option<(u64, &str, &str)>) -> Deployment {
    Deployment {
        env: env.to_string(),
        image: Some(format!("ghcr.io/acme/api:{sha_seed:040x}")),
        sha: Some(format!("{sha_seed:040x}")),
        pull: pr.map(pull_ref),
        error: None,
        fetched_at: Some(UNIX_EPOCH + Duration::from_secs(NOW - 6 * 86_400)),
        ..Deployment::default()
    }
}

pub fn condition(kind: &str, status: &str, reason: &str, message: &str) -> Condition {
    Condition {
        kind: kind.to_string(),
        status: status.to_string(),
        reason: reason.to_string(),
        message: message.to_string(),
    }
}

pub fn waiting(reason: &str) -> Waiting {
    Waiting {
        reason: reason.to_string(),
        message: String::new(),
    }
}

pub fn entry(position: u64, number: u64, author: &str, title: &str) -> QueueEntry {
    QueueEntry {
        repo: "acme/webapp".to_string(),
        position,
        state: QueueState::Queued,
        number,
        title: title.to_string(),
        author: author.to_string(),
        url: format!("https://github.com/acme/webapp/pull/{number}"),
        node_id: format!("PR_kwDOAcme{number}"),
        head_oid: format!("8c1f2a7d{number:032x}"),
        head_sha: format!("{number:040x}"),
        checks: CheckState::None,
        eta: None,
        enqueued_at: Some(UNIX_EPOCH + Duration::from_secs(NOW - 20 * 60)),
        solo: false,
        jump: false,
        run: None,
    }
}

pub fn failed(stage: Stage, message: &str) -> io::Result<Input> {
    failed_in(stage, 0, message)
}

pub fn failed_in(stage: Stage, tab: usize, message: &str) -> io::Result<Input> {
    Ok(Input::Data(stage, tab, Err(message.to_string().into())))
}

pub fn fetching(stage: Stage) -> io::Result<Input> {
    Ok(Input::Fetching(stage, 0))
}

pub fn tick_at_ms(millis: u64) -> io::Result<Input> {
    Ok(Input::Tick(UNIX_EPOCH + Duration::from_millis(millis)))
}

pub fn tick_at(secs: u64) -> io::Result<Input> {
    Ok(Input::Tick(UNIX_EPOCH + Duration::from_secs(secs)))
}

pub fn health_key(period: Period, since: SystemTime) -> HealthKey {
    HealthKey {
        repo: "acme/webapp".to_string(),
        period,
        since,
    }
}

pub fn health_event(at: SystemTime, kind: EventKind) -> Event {
    Event { at, kind }
}

pub struct Harness {
    pub terminal: Terminal<TestBackend>,
    pub app: App,
    pub opener: FakeOpener,
    pub requests: Vec<Request>,
}

impl Harness {
    pub fn new() -> Self {
        Self::with_size(160, 12)
    }

    pub fn with_size(width: u16, height: u16) -> Self {
        Self::with_config(width, height, Config::default())
    }

    pub fn with_config(width: u16, height: u16, config: Config) -> Self {
        Self {
            terminal: Terminal::new(TestBackend::new(width, height)).unwrap(),
            app: App::at(UNIX_EPOCH + Duration::from_secs(NOW), config),
            opener: FakeOpener::default(),
            requests: Vec::new(),
        }
    }

    pub fn run(&mut self, inputs: Vec<io::Result<Input>>) -> io::Result<()> {
        let requests = &mut self.requests;
        run(
            &mut self.terminal,
            &mut self.app,
            inputs.into_iter(),
            &self.opener,
            |request| requests.push(request),
        )
    }

    pub fn screen(&self) -> String {
        let buffer = self.terminal.backend().buffer();
        let width = buffer.area.width as usize;
        buffer
            .content
            .chunks(width)
            .map(|row| row.iter().map(|c| shown(c.symbol())).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn links(&self) -> Vec<(String, String)> {
        let buffer = self.terminal.backend().buffer();
        let width = buffer.area.width as usize;
        let mut found: Vec<(&str, String)> = Vec::new();
        for column in 0..Stage::ALL.len() {
            let span = column * width / 4..(column + 1) * width / 4;
            for row in buffer.content.chunks(width) {
                let mut open = false;
                for cell in &row[span.clone()] {
                    let Some((target, text)) = hyperlink(cell.symbol()) else {
                        open = false;
                        continue;
                    };
                    match found.last_mut().filter(|last| open && last.0 == target) {
                        Some(last) => last.1.push_str(text),
                        None => found.push((target, text.to_string())),
                    }
                    open = true;
                }
            }
        }
        found
            .into_iter()
            .map(|(target, text)| {
                let url = target.split_once(';').map_or("", |(_, url)| url);
                (text, url.to_string())
            })
            .collect()
    }

    pub fn cell(&self, x: u16, y: u16) -> &ratatui::buffer::Cell {
        &self.terminal.backend().buffer()[(x, y)]
    }
}

fn hyperlink(symbol: &str) -> Option<(&str, &str)> {
    let rest = symbol.strip_prefix("\x1b]8;")?;
    let (target, rest) = rest.split_once("\x1b\\")?;
    let text = rest.strip_suffix("\x1b]8;;\x1b\\")?;
    Some((target, text))
}

fn shown(symbol: &str) -> &str {
    hyperlink(symbol).map_or(symbol, |(_, text)| text)
}

pub fn pr(number: u64, title: &str) -> PullRequest {
    PullRequest {
        number,
        title: title.to_string(),
        url: format!("https://github.com/acme/webapp/pull/{number}"),
        repo: "acme/webapp".to_string(),
        checks: CheckState::Success,
        updated_at: Some(UNIX_EPOCH + Duration::from_secs(NOW - 2 * 3600)),
        ..PullRequest::default()
    }
}

pub fn merge_target(number: u64, title: &str) -> MergeTarget {
    MergeTarget {
        number,
        repo: "acme/webapp".to_string(),
        title: title.to_string(),
        head_oid: format!("8c1f2a7d{number}"),
        method: MergeMethod::Squash,
    }
}

pub fn update_target(number: u64, title: &str, method: UpdateMethod) -> UpdateTarget {
    UpdateTarget {
        number,
        repo: "acme/webapp".to_string(),
        title: title.to_string(),
        head_oid: format!("8c1f2a7d{number}"),
        method,
    }
}

pub fn status_target(number: u64, title: &str, change: StatusChange) -> StatusTarget {
    StatusTarget {
        number,
        repo: "acme/webapp".to_string(),
        title: title.to_string(),
        head_oid: format!("8c1f2a7d{number}"),
        change,
    }
}

pub fn checkout_target(number: u64, dir: Option<&str>) -> CheckoutTarget {
    CheckoutTarget {
        number,
        repo: "acme/webapp".to_string(),
        dir: dir.map(PathBuf::from),
    }
}

pub fn sync_target(env: &str, app: &str, behind: usize) -> SyncTarget {
    SyncTarget {
        env: env.to_string(),
        target: String::new(),
        app: app.to_string(),
        behind,
    }
}

pub fn compare_ask(base_seed: u64, oldest_seed: u64) -> CompareAsk {
    CompareAsk {
        tab: 0,
        repo: "acme/webapp".to_string(),
        base: format!("{base_seed:040x}"),
        oldest: format!("{oldest_seed:040x}"),
    }
}

pub fn compared(
    base_seed: u64,
    oldest_seed: u64,
    result: Result<Comparison, &str>,
) -> io::Result<Input> {
    Ok(Input::Compared(
        compare_ask(base_seed, oldest_seed),
        result.map_err(|err| err.to_string().into()),
    ))
}

pub fn behind_by(by: usize, secs_ago: u64) -> Comparison {
    Comparison::Behind {
        by,
        since: Some(UNIX_EPOCH + Duration::from_secs(NOW - secs_ago)),
    }
}

fn pull_ref((number, author, title): (u64, &str, &str)) -> PullRef {
    PullRef {
        number,
        title: title.to_string(),
        author: author.to_string(),
        url: format!("https://github.com/acme/webapp/pull/{number}"),
    }
}

pub fn time_out_once_ready<C, T>(
    ready: &std::path::Path,
    mut client: C,
    with: impl Fn(C, Duration) -> C,
    call: impl Fn(&C) -> T,
) -> T {
    let mut deadline = Duration::from_millis(300);
    loop {
        client = with(client, deadline);
        let answer = call(&client);
        if ready.exists() || deadline > Duration::from_secs(30) {
            return answer;
        }
        deadline *= 2;
    }
}

fn on_pages(prs: Vec<PullRequest>, pages: usize) -> Vec<PullRequest> {
    let per_page = prs.len().div_ceil(pages.max(1)).max(1);
    prs.into_iter()
        .enumerate()
        .map(|(index, mut pr)| {
            pr.page = index / per_page;
            pr
        })
        .collect()
}
