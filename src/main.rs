use std::collections::HashMap;
use std::env;
use std::io;
use std::panic;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use conveyor::app::{
    App, CheckoutTarget, CompareAsk, HealthAsked, HealthKey, Input, MergeTarget, Request, Rows,
    Stage, StatusTarget, SyncTarget, UpdateTarget, run,
};
use conveyor::cli::{self, Command};
use conveyor::config::{self, Config, Deploy, Repo, expand_home};
use conveyor::crash;
use conveyor::events;
use conveyor::log::{self, Log};
use conveyor::open::{DemoOpener, Opener, SystemOpener};
use conveyor::refresh;
use conveyor::sources::argocd::{Argocd, CliArgocd};
use conveyor::sources::demo::{self, Demo};
use conveyor::sources::fetch::{
    BuildsSource, DeploySource, fetch_compare, fetch_jobs, fetch_log, fetch_prs, fetch_queue,
    repos, rerun_failed,
};
use conveyor::sources::github::{CliGh, Github};
use conveyor::sources::health::RateLimit;
use conveyor::sources::health_cache::{self, HealthCache};
use conveyor::sources::kube::{CliKubectl, Kube};
use conveyor::sources::newrelic::{CliNewrelic, Newrelic};
use conveyor::worker;

fn main() -> ExitCode {
    let command = match cli::parse(env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("conveyor {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Command::Log) => {
            return match log_path() {
                Some(path) => {
                    println!("{}", path.display());
                    ExitCode::SUCCESS
                }
                None => fail("no log: HOME is not an absolute path"),
            };
        }
        Ok(command) => command,
        Err(err) => return fail(&err),
    };
    let (config, config_error) = match config::load(&config_path()) {
        Ok(config) => (config, None),
        Err(err) => (Config::default(), Some(err.to_string())),
    };
    if let Some(err) = &config_error {
        eprintln!("conveyor: {err}");
    }
    let result = match command {
        Command::Config if config_error.is_some() => return ExitCode::FAILURE,
        Command::Config => {
            print!("{}", config.to_toml());
            Ok(())
        }
        Command::Tui => {
            let log = log_path().map_or_else(Log::default, |path| Log::open(&path));
            let gh_log = log.clone();
            let kube_log = log.clone();
            let context_log = log.clone();
            let argocd = CliArgocd::default().with_log(log.clone());
            let newrelic = CliNewrelic::default().with_log(log.clone());
            tui(
                (config, config_error),
                log,
                move || CliGh::default().with_log(gh_log.clone()),
                move || CliKubectl::default().with_log(kube_log.clone()),
                (argocd, newrelic),
                SystemOpener::default().with_kube(CliKubectl::default().with_log(context_log)),
                false,
            )
        }
        Command::Demo => {
            if let Err(err) = pin_demo_clock() {
                return fail(&err);
            }
            tui(
                (demo::config(config), config_error),
                Log::default(),
                Demo::default,
                Demo::default,
                (Demo, Demo),
                DemoOpener::default(),
                true,
            )
        }
        Command::Help | Command::Version | Command::Log => Ok(()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(&err.to_string()),
    }
}

fn pin_demo_clock() -> Result<(), String> {
    let Ok(text) = env::var("CONVEYOR_DEMO_NOW") else {
        return Ok(());
    };
    let at = chrono::DateTime::parse_from_rfc3339(&text)
        .map_err(|_| format!("CONVEYOR_DEMO_NOW is not an RFC 3339 time: {text}"))?;
    events::pin_clock(at.into());
    Ok(())
}

fn config_path() -> PathBuf {
    config::path(
        env::var_os("CONVEYOR_CONFIG").map(PathBuf::from),
        env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        &env::var_os("HOME").map(PathBuf::from).unwrap_or_default(),
    )
}

fn log_path() -> Option<PathBuf> {
    log::path(
        env::var_os("CONVEYOR_LOG").map(PathBuf::from),
        env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        &env::var_os("HOME").map(PathBuf::from).unwrap_or_default(),
        &log::program_name(env::args_os().next()),
    )
}

fn health_writer(
    gh: impl Github + Sync + Send + 'static,
    latest: Arc<Mutex<Option<HealthKey>>>,
    asked: Arc<HealthAsked>,
    rate_limit: Arc<Mutex<RateLimit>>,
    cache: Option<HealthCache>,
) -> mpsc::Sender<worker::Writing> {
    let (writes, writings) = mpsc::channel();
    thread::Builder::new()
        .name("health writer".into())
        .spawn(move || {
            let pacing = worker::Pacing {
                latest: &latest,
                rate_limit: &rate_limit,
                now: &events::now,
                wait: &thread::sleep,
                cache: cache.as_ref(),
                asked: &asked,
                write: &|_| {},
            };
            for writing in writings {
                let _ = crash::catch(|| worker::write_health(&gh, writing, &pacing));
            }
        })
        .expect("the health writer thread starts");
    writes
}

fn health_cache() -> Option<HealthCache> {
    health_cache::root(
        env::var_os("XDG_CACHE_HOME").map(PathBuf::from),
        &env::var_os("HOME").map(PathBuf::from).unwrap_or_default(),
    )
    .map(HealthCache::new)
}

fn fail(message: &str) -> ExitCode {
    eprintln!("conveyor: {message}");
    ExitCode::FAILURE
}

type Inputs = mpsc::Sender<io::Result<Input>>;

fn tui<G, K>(
    (config, config_error): (Config, Option<String>),
    log: Log,
    gh: impl Fn() -> G,
    kube: impl Fn() -> K,
    (argocd, newrelic): (
        impl Argocd + Send + 'static,
        impl Newrelic + Send + Sync + 'static,
    ),
    opener: impl Opener,
    demo: bool,
) -> io::Result<()>
where
    G: Github + Send + Sync + 'static,
    K: Kube + Sync + Send + 'static,
{
    log.line(&format!(
        "conveyor {} started; config {}",
        env!("CARGO_PKG_VERSION"),
        config_path().display()
    ));
    if let Some(err) = &config_error {
        log.line(&format!("config error: {err}"));
    }
    let mut terminal = ratatui::init();
    panic::set_hook(crash::hook(log.clone(), panic::take_hook()));
    let (tx, rx) = mpsc::channel::<io::Result<Input>>();
    let mut refreshers: HashMap<Stage, mpsc::Sender<refresh::Ask>> = HashMap::new();
    let pages = refresh::Pages::new(config.prs.tabs().len());
    refreshers.insert(
        Stage::Prs,
        spawn_prs_fetcher(gh(), config.clone(), pages.clone(), tx.clone()),
    );
    refreshers.insert(
        Stage::Queue,
        spawn_queue_fetcher(gh(), config.clone(), tx.clone()),
    );
    refreshers.insert(
        Stage::Builds,
        spawn_builds_fetchers(&gh, &config, tx.clone()),
    );
    if let Some(refresh) = spawn_deploy_fetchers(&gh, &kube, &config, tx.clone()) {
        refreshers.insert(Stage::Deployed, refresh);
    }
    let jobs_gh = gh();
    let jobs = worker::spawn(tx.clone(), move |(repo, run_id): (String, u64)| {
        Input::Jobs(run_id, fetch_jobs(&jobs_gh, &repo, run_id))
    });
    let logs_gh = gh();
    let logs = worker::spawn(
        tx.clone(),
        move |(repo, run_id, job_id): (String, u64, u64)| {
            Input::Log(job_id, fetch_log(&logs_gh, &repo, run_id, job_id))
        },
    );
    let reruns_gh = gh();
    let reruns = worker::spawn(tx.clone(), move |(repo, run_ids): (String, Vec<u64>)| {
        Input::Rerun(rerun_failed(&reruns_gh, &repo, &run_ids))
    });
    let merges_gh = gh();
    let merges = worker::spawn(tx.clone(), move |target: MergeTarget| {
        let result = merges_gh.merge(&target.repo, target.number, target.method, &target.head_oid);
        Input::Merged(target, result)
    });
    let updates_gh = gh();
    let updates = worker::spawn(tx.clone(), move |target: UpdateTarget| {
        let result = updates_gh.update_branch(&target.repo, target.number, target.method);
        Input::BranchUpdated(target, result)
    });
    let statuses_gh = gh();
    let statuses = worker::spawn(tx.clone(), move |target: StatusTarget| {
        let result = statuses_gh.change_status(&target.repo, target.number, &target.change);
        Input::StatusChanged(target, result)
    });
    let checkouts_gh = gh();
    let home = env::var_os("HOME").map(PathBuf::from);
    let checkouts = worker::spawn(tx.clone(), move |target: CheckoutTarget| {
        let dir = target
            .dir
            .as_deref()
            .map(|dir| expand_home(dir, home.as_deref()));
        let result = checkouts_gh.checkout(&target.repo, target.number, dir.as_deref());
        Input::CheckedOut(target, result)
    });
    let states_gh = gh();
    let states = worker::spawn(tx.clone(), move |worker::PrStateAsk { repo, number }| {
        let result = states_gh.pr_state(&repo, number);
        Input::PrState {
            repo,
            number,
            result,
        }
    });
    let compares_gh = gh();
    let compares = worker::spawn(tx.clone(), move |ask: CompareAsk| {
        let result = fetch_compare(&compares_gh, &ask.repo, &ask.base, &ask.oldest);
        Input::Compared(ask, result)
    });
    let syncs = worker::spawn(tx.clone(), move |target: SyncTarget| {
        let result = argocd.sync(&target.app);
        Input::Synced(target, result)
    });
    let newrelic = Arc::new(newrelic);
    let memory_latest = Arc::new(Mutex::new(None));
    let newest_memory = Arc::clone(&memory_latest);
    let memory_newrelic = Arc::clone(&newrelic);
    let memories = worker::spawn(tx.clone(), move |ask: conveyor::app::MemoryAsk| {
        worker::read_memory(&*memory_newrelic, ask, &newest_memory)
    });
    let usage_latest = Arc::new(Mutex::new(None));
    let newest_usage = Arc::clone(&usage_latest);
    let usage_newrelic = Arc::clone(&newrelic);
    let usages = worker::spawn(tx.clone(), move |ask: conveyor::app::UsageAsk| {
        worker::read_usage(&*usage_newrelic, ask, &newest_usage)
    });
    let hots = worker::spawn(tx.clone(), move |ask: conveyor::app::HotAsk| {
        worker::read_hot(&*newrelic, ask)
    });
    let utc_offset_secs = chrono::Local::now().offset().local_minus_utc();
    let health_gh = gh();
    let health_latest = Arc::new(Mutex::new(None));
    let latest = Arc::clone(&health_latest);
    let health_asked = Arc::new(HealthAsked::default());
    let asked = Arc::clone(&health_asked);
    let rate_limit = Arc::new(Mutex::new(RateLimit::default()));
    let health_cache = (!demo).then(health_cache).flatten();
    let writes = health_writer(
        gh(),
        Arc::clone(&health_latest),
        Arc::clone(&health_asked),
        Arc::clone(&rate_limit),
        health_cache.clone(),
    );
    let health = worker::spawn_reporting(tx.clone(), move |ask: worker::HealthAsk, report| {
        let write = |writing| {
            let _ = writes.send(writing);
        };
        let pacing = worker::Pacing {
            latest: &latest,
            rate_limit: &rate_limit,
            now: &events::now,
            wait: &thread::sleep,
            cache: health_cache.as_ref(),
            asked: &asked,
            write: &write,
        };
        if ask.fresh {
            worker::reread_health(&health_gh, ask.key, utc_offset_secs, &pacing, report)
        } else {
            worker::read_health(&health_gh, ask.key, utc_offset_secs, &pacing, report)
        }
    });
    events::start(tx);
    let mut app = App::new(config);
    app.notice = config_error;
    app.demo = demo;
    app.utc_offset_secs = utc_offset_secs;
    app.health_latest = health_latest;
    app.memory_latest = memory_latest;
    app.usage_latest = usage_latest;
    app.health_asked = health_asked;
    let result = run(
        &mut terminal,
        &mut app,
        rx.into_iter(),
        &opener,
        |request| match request {
            Request::Refresh(stage, tab) => {
                if let Some(refresh) = refreshers.get(&stage) {
                    let _ = refresh.send(refresh::Ask::Watch(tab));
                }
            }
            Request::RefreshOnce(stage, tab) => {
                if let Some(refresh) = refreshers.get(&stage) {
                    let _ = refresh.send(refresh::Ask::Once(tab));
                }
            }
            Request::MorePrs(tab) => {
                if let Some(refresh) = refreshers.get(&Stage::Prs).filter(|_| pages.ask(tab)) {
                    let _ = refresh.send(refresh::Ask::Once(tab));
                }
            }
            Request::Jobs { repo, run_id } => {
                let _ = jobs.send((repo, run_id));
            }
            Request::Log {
                repo,
                run_id,
                job_id,
            } => {
                let _ = logs.send((repo, run_id, job_id));
            }
            Request::Merge(target) => {
                let _ = merges.send(target);
            }
            Request::UpdateBranch(target) => {
                let _ = updates.send(target);
            }
            Request::ChangeStatus(target) => {
                let _ = statuses.send(target);
            }
            Request::Checkout(target) => {
                let _ = checkouts.send(target);
            }
            Request::Sync(target) => {
                let _ = syncs.send(target);
            }
            Request::Rerun { repo, run_ids } => {
                let _ = reruns.send((repo, run_ids));
            }
            Request::Health(key) => {
                let _ = health.send(worker::HealthAsk { key, fresh: false });
            }
            Request::RereadHealth(key) => {
                let _ = health.send(worker::HealthAsk { key, fresh: true });
            }
            Request::Memory(ask) => {
                let _ = memories.send(ask);
            }
            Request::Usage(ask) => {
                let _ = usages.send(ask);
            }
            Request::Hot(ask) => {
                let _ = hots.send(ask);
            }
            Request::Compare(ask) => {
                let _ = compares.send(ask);
            }
            Request::PrState { repo, number } => {
                let _ = states.send(worker::PrStateAsk { repo, number });
            }
        },
    );
    if let Ok(mut latest) = app.health_latest.lock() {
        *latest = None;
    }
    ratatui::restore();
    log.line("conveyor quit");
    result
}

fn spawn_prs_fetcher(
    gh: impl Github + Send + 'static,
    config: Config,
    pages: refresh::Pages,
    tx: Inputs,
) -> mpsc::Sender<refresh::Ask> {
    let interval = Duration::from_secs(config.prs.refresh_secs);
    let tabs = if config.prs.background_tabs {
        config.prs.tabs().len()
    } else {
        1
    };
    refresh::spawn(Stage::Prs, interval, tabs, tx, move |tab| {
        let read = pages.start(tab);
        let fetched = fetch_prs(&gh, &config, tab, read);
        pages.finish(tab, read, &fetched);
        fetched.map(Rows::Prs)
    })
}

fn spawn_queue_fetcher(
    gh: impl Github + Send + 'static,
    config: Config,
    tx: Inputs,
) -> mpsc::Sender<refresh::Ask> {
    let interval = Duration::from_secs(config.repo.first().map_or(30, |repo| repo.refresh_secs));
    let mut watched: Option<Vec<Repo>> = None;
    refresh::spawn(Stage::Queue, interval, 1, tx, move |tab| {
        if watched.is_none() {
            watched = Some(repos(&gh, &config)?);
        }
        let repo = watched
            .iter()
            .flatten()
            .nth(tab)
            .ok_or_else(|| "no repository to watch".to_string())?;
        fetch_queue(&gh, repo).map(Rows::Queue)
    })
}

fn spawn_builds_fetchers<G: Github + Send + 'static>(
    gh: impl Fn() -> G,
    config: &Config,
    tx: Inputs,
) -> mpsc::Sender<refresh::Ask> {
    let intervals = (0..config.repo.len().max(1))
        .map(|tab| Duration::from_secs(config.repo.get(tab).map_or(30, |repo| repo.refresh_secs)))
        .collect();
    refresh::spawn_each(Stage::Builds, intervals, tx, |tab| {
        let gh = gh();
        let config = config.clone();
        let mut source: Option<BuildsSource> = None;
        move || {
            if source.is_none() {
                let repo = repos(&gh, &config)?
                    .into_iter()
                    .nth(tab)
                    .ok_or_else(|| "no repository to watch".to_string())?;
                source = Some(BuildsSource::new(repo));
            }
            let source = source
                .as_mut()
                .ok_or_else(|| "no repository to watch".to_string())?;
            let builds = source.fetch(&gh, events::now())?;
            Ok(Rows::Builds(source.into_builds(builds)))
        }
    })
}

fn spawn_deploy_fetchers<G, K>(
    gh: impl Fn() -> G,
    kube: impl Fn() -> K,
    config: &Config,
    tx: Inputs,
) -> Option<mpsc::Sender<refresh::Ask>>
where
    G: Github + Send + 'static,
    K: Kube + Sync + Send + 'static,
{
    let deploys: Vec<(String, Deploy)> = config
        .deploys()
        .map(|(repo, deploy)| (repo.name.clone(), deploy.clone()))
        .collect();
    if deploys.is_empty() {
        return None;
    }
    let intervals = deploys
        .iter()
        .map(|(_, deploy)| Duration::from_secs(deploy.refresh_secs))
        .collect();
    Some(refresh::spawn_each(Stage::Deployed, intervals, tx, |tab| {
        let gh = gh();
        let kube = kube();
        let (repo, deploy) = deploys[tab].clone();
        let mut source = DeploySource::new(repo, deploy);
        move || Ok(Rows::Deployed(source.fetch(&gh, &kube, events::now())))
    }))
}
