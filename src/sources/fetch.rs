use crate::config::{Config, Repo};
use crate::model::builds::Builds;
use crate::model::prs::PullRequest;
use crate::model::queue::{Queue, parse_merge_group_runs};
use crate::sources::failure::Failure;
use crate::sources::github::Github;

pub const PRS_QUERY: &str = include_str!("queries/prs.graphql");
const PR_CHECKS_QUERY: &str = include_str!("queries/pr_checks.graphql");
const MAX_CHECK_PAGES: usize = 10;
pub const QUEUE_QUERY: &str = include_str!("queries/queue.graphql");
const QUEUE_LIMIT: usize = 20;
pub const HISTORY_QUERY: &str = include_str!("queries/history.graphql");
const HISTORY_PAGES: usize = 10;

pub fn fetch_prs(
    gh: &impl Github,
    config: &Config,
    tab: usize,
) -> Result<Vec<PullRequest>, Failure> {
    let tab = config
        .prs
        .tabs()
        .into_iter()
        .nth(tab)
        .ok_or_else(|| format!("no My PRs tab {}", tab + 1))?;
    let mut value = gh.graphql(
        PRS_QUERY,
        &[
            ("q", tab.query.as_str().into()),
            ("first", tab.limit.unwrap_or(config.prs.limit).into()),
        ],
    )?;
    if let Some(prs) = value
        .pointer_mut("/data/search/nodes")
        .and_then(|v| v.as_array_mut())
    {
        for pr in prs {
            read_remaining_checks(gh, pr)?;
        }
    }
    Ok(crate::model::prs::parse(&value)?)
}

fn read_remaining_checks(gh: &impl Github, pr: &mut serde_json::Value) -> Result<(), Failure> {
    let Some(id) = pr.get("id").and_then(|v| v.as_str()).map(str::to_string) else {
        return Ok(());
    };
    for _ in 0..MAX_CHECK_PAGES {
        let Some(contexts) = pr.pointer_mut("/statusCheckRollup/contexts") else {
            return Ok(());
        };
        let after = match contexts.get("pageInfo") {
            Some(page) if page.get("hasNextPage") == Some(&serde_json::Value::Bool(true)) => page
                .get("endCursor")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            _ => return Ok(()),
        };
        let mut next = gh.graphql(
            PR_CHECKS_QUERY,
            &[("id", id.as_str().into()), ("after", after.into())],
        )?;
        let Some(page) = next.pointer_mut("/data/node/statusCheckRollup/contexts") else {
            return Ok(());
        };
        let nodes = page
            .get_mut("nodes")
            .and_then(|v| v.as_array_mut())
            .map(std::mem::take)
            .unwrap_or_default();
        if let Some(kept) = contexts.get_mut("nodes").and_then(|v| v.as_array_mut()) {
            kept.extend(nodes);
        }
        contexts["pageInfo"] = page.get("pageInfo").cloned().unwrap_or_default();
    }
    Ok(())
}

pub fn fetch_jobs(
    gh: &impl Github,
    repo: &str,
    run_id: u64,
) -> Result<Vec<crate::model::jobs::Job>, Failure> {
    let value = gh.rest(&format!(
        "repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"
    ))?;
    Ok(crate::model::jobs::parse_jobs(&value))
}

pub fn fetch_compare(
    gh: &impl Github,
    repo: &str,
    base: &str,
    oldest: &str,
) -> Result<crate::model::deployed::Comparison, Failure> {
    let (owner, name) = repo
        .split_once('/')
        .ok_or_else(|| format!("repository `{repo}` is not <owner>/<name>"))?;
    let mut walk = crate::model::history::FirstParents::new(base, oldest);
    for _ in 0..HISTORY_PAGES {
        let mut vars = vec![
            ("owner", owner.into()),
            ("name", name.into()),
            ("base", base.into()),
            ("oldest", oldest.into()),
        ];
        if let Some(after) = walk.after() {
            vars.push(("after", after.into()));
        }
        let page = gh
            .graphql(HISTORY_QUERY, &vars)
            .map_err(|failure| with_reset(gh, failure))?;
        walk.read(&page)?;
        if let Some(comparison) = walk.comparison() {
            return Ok(comparison);
        }
    }
    Ok(crate::model::deployed::Comparison::TooFar)
}

fn with_reset(gh: &impl Github, failure: Failure) -> Failure {
    if failure.kind() != crate::sources::failure::FailureKind::RateLimited {
        return failure;
    }
    let reset = gh.rest("rate_limit").ok().and_then(|limits| {
        let graphql = limits.pointer("/resources/graphql")?;
        (graphql.get("remaining")?.as_u64()? == 0).then_some(())?;
        graphql.get("reset")?.as_u64()
    });
    match reset {
        Some(secs) => {
            failure.resetting_at(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
        }
        None => failure,
    }
}

/// How many lines of the failed step's log the details pane keeps.
pub const LOG_TAIL: usize = 40;

pub fn fetch_log(
    gh: &impl Github,
    repo: &str,
    run_id: u64,
    job_id: u64,
) -> Result<Vec<String>, Failure> {
    let text = gh.log_failed(repo, run_id, job_id)?;
    Ok(crate::model::log::tail(&text, LOG_TAIL))
}

pub fn rerun_failed(
    gh: &impl Github,
    repo: &str,
    run_ids: &[u64],
) -> Vec<(u64, Result<(), Failure>)> {
    run_ids
        .iter()
        .map(|run_id| (*run_id, gh.rerun_failed(repo, *run_id)))
        .collect()
}

pub fn repos(gh: &impl Github, config: &Config) -> Result<Vec<Repo>, Failure> {
    if !config.repo.is_empty() {
        return Ok(config.repo.clone());
    }
    let name = gh.current_repo().map_err(|err| {
        let message = format!("no [[repo]] configured and the current directory has none: {err}");
        err.reworded(message)
    })?;
    Ok(vec![Repo {
        name,
        ..Repo::default()
    }])
}

pub fn fetch_queue(gh: &impl Github, repo: &Repo) -> Result<Queue, Failure> {
    let (owner, name) = repo
        .name
        .split_once('/')
        .ok_or_else(|| format!("repo `{}` must be owner/name", repo.name))?;
    let value = gh.graphql(
        QUEUE_QUERY,
        &[
            ("owner", owner.into()),
            ("name", name.into()),
            ("first", QUEUE_LIMIT.into()),
        ],
    )?;
    let mut queue = crate::model::queue::parse(&value)?;
    queue.repo = repo.name.clone();
    if !queue.entries.is_empty()
        && let Ok(runs) = gh.rest(&format!(
            "repos/{}/actions/runs?event=merge_group&per_page=30",
            repo.name
        ))
    {
        queue.attach_runs(&parse_merge_group_runs(&runs));
    }
    Ok(queue)
}

const DEFAULT_WORKFLOWS: [&str; 8] = [
    "CI/CD",
    "cicd.yml",
    "CI",
    "ci",
    "ci.yml",
    "build",
    "build.yml",
    "main.yml",
];

const MISS_RETRY: std::time::Duration = std::time::Duration::from_secs(120);

enum Known {
    Pull(crate::model::builds::PullRef),
    Missing(std::time::SystemTime),
}

pub struct Pulls {
    repo: String,
    cache: std::collections::HashMap<String, Known>,
    refused: std::collections::HashSet<String>,
}

impl Pulls {
    pub fn new(repo: String) -> Self {
        Self {
            repo,
            cache: std::collections::HashMap::new(),
            refused: std::collections::HashSet::new(),
        }
    }

    pub fn prefetch(
        &mut self,
        gh: &impl Github,
        commits: &[(&str, Option<u64>)],
        now: std::time::SystemTime,
    ) {
        self.refused.clear();
        let Some((owner, name)) = self.repo.split_once('/') else {
            return;
        };
        let mut unknown: Vec<&str> = commits
            .iter()
            .map(|(sha, _)| *sha)
            .filter(|sha| is_commit_sha(sha) && !self.known(sha, now))
            .collect();
        unknown.sort_unstable();
        unknown.dedup();
        if unknown.is_empty() {
            return;
        }
        let Ok(answer) = gh.graphql(
            &commit_pulls_query(&unknown),
            &[("owner", owner.into()), ("name", name.into())],
        ) else {
            self.refused = unknown.into_iter().map(str::to_string).collect();
            return;
        };
        for (sha, associated) in crate::model::builds::parse_commit_pulls(&answer) {
            let Some((_, number)) = commits.iter().find(|(wanted, _)| *wanted == sha) else {
                continue;
            };
            let pull = associated.or_else(|| self.fallback(gh, &sha, *number));
            self.remember(&sha, pull, now);
        }
    }

    pub fn for_sha(
        &mut self,
        gh: &impl Github,
        sha: &str,
        number: Option<u64>,
        now: std::time::SystemTime,
    ) -> Option<crate::model::builds::PullRef> {
        match self.cache.get(sha) {
            Some(Known::Pull(pull)) => return Some(pull.clone()),
            Some(Known::Missing(at)) if fresh(*at, now) => return None,
            _ if self.refused.contains(sha) => return None,
            _ => {}
        }
        let associated = gh
            .rest(&format!("repos/{}/commits/{sha}/pulls", self.repo))
            .ok()?;
        let pull = crate::model::builds::parse_pull_numbers(&associated)
            .or_else(|| self.fallback(gh, sha, number));
        self.remember(sha, pull, now)
    }

    fn known(&self, sha: &str, now: std::time::SystemTime) -> bool {
        match self.cache.get(sha) {
            Some(Known::Pull(_)) => true,
            Some(Known::Missing(at)) => fresh(*at, now),
            None => false,
        }
    }

    fn fallback(
        &self,
        gh: &impl Github,
        sha: &str,
        number: Option<u64>,
    ) -> Option<crate::model::builds::PullRef> {
        match number {
            Some(number) => self.landed(gh, sha, number),
            None => self.by_squash_suffix(gh, sha),
        }
    }

    fn remember(
        &mut self,
        sha: &str,
        pull: Option<crate::model::builds::PullRef>,
        now: std::time::SystemTime,
    ) -> Option<crate::model::builds::PullRef> {
        let known = match &pull {
            Some(pull) => Known::Pull(pull.clone()),
            None => Known::Missing(now),
        };
        self.cache.insert(sha.to_string(), known);
        pull
    }

    fn by_squash_suffix(
        &self,
        gh: &impl Github,
        sha: &str,
    ) -> Option<crate::model::builds::PullRef> {
        let commit = gh
            .rest(&format!("repos/{}/commits/{sha}", self.repo))
            .ok()?;
        let message = commit.pointer("/commit/message")?.as_str()?;
        let number = crate::model::builds::pr_number_from_title(message.lines().next()?)?;
        self.landed(gh, sha, number)
    }

    fn landed(
        &self,
        gh: &impl Github,
        sha: &str,
        number: u64,
    ) -> Option<crate::model::builds::PullRef> {
        let value = gh
            .rest(&format!("repos/{}/pulls/{number}", self.repo))
            .ok()?;
        let is = |key: &str| value.pointer(key).and_then(|v| v.as_str()) == Some(sha);
        if !is("/merge_commit_sha") && !is("/head/sha") {
            return None;
        }
        crate::model::builds::parse_pull(&value)
    }
}

fn is_commit_sha(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn commit_pulls_query(shas: &[&str]) -> String {
    let commits: String = shas
        .iter()
        .enumerate()
        .map(|(index, sha)| {
            format!(
                "c{index}: object(oid: \"{sha}\") {{ ... on Commit {{ oid associatedPullRequests(first: 1) {{ nodes {{ number title url author {{ login __typename }} }} }} }} }} "
            )
        })
        .collect();
    format!(
        "query($owner: String!, $name: String!) {{ repository(name: $name, owner: $owner) {{ {commits}}} }}"
    )
}

fn fresh(at: std::time::SystemTime, now: std::time::SystemTime) -> bool {
    now.duration_since(at)
        .is_ok_and(|elapsed| elapsed < MISS_RETRY)
}

pub struct BuildsSource {
    repo: Repo,
    workflow: Option<String>,
    branch: Option<String>,
    pulls: Pulls,
}

impl BuildsSource {
    pub fn new(repo: Repo) -> Self {
        Self {
            pulls: Pulls::new(repo.name.clone()),
            branch: repo.branch.clone(),
            repo,
            workflow: None,
        }
    }

    pub fn fetch(
        &mut self,
        gh: &impl Github,
        now: std::time::SystemTime,
    ) -> Result<Vec<crate::model::builds::Build>, Failure> {
        let workflow = self.workflow(gh)?;
        let branch = query_value(&self.branch(gh)?);
        let runs = gh.rest(&format!(
            "repos/{}/actions/workflows/{workflow}/runs?branch={branch}&event=push&per_page={}",
            self.repo.name, self.repo.builds
        ))?;
        let mut builds = crate::model::builds::parse_runs(&runs);
        let commits: Vec<(&str, Option<u64>)> = builds
            .iter()
            .map(|build| (build.sha.as_str(), build.pr_number))
            .collect();
        self.pulls.prefetch(gh, &commits, now);
        for build in &mut builds {
            let sha = build.sha.clone();
            build.pull = self.pulls.for_sha(gh, &sha, build.pr_number, now);
        }
        Ok(builds)
    }

    pub fn into_builds(&self, builds: Vec<crate::model::builds::Build>) -> Builds {
        Builds {
            repo: self.repo.name.clone(),
            branch: self.branch.clone().unwrap_or_default(),
            builds,
        }
    }

    fn branch(&mut self, gh: &impl Github) -> Result<String, Failure> {
        if let Some(branch) = &self.branch {
            return Ok(branch.clone());
        }
        let repository = gh
            .rest(&format!("repos/{}", self.repo.name))
            .map_err(|failure| {
                let said = format!(
                    "reading the default branch of {}: {failure}; set branch under its [[repo]]",
                    self.repo.name
                );
                failure.reworded(said)
            })?;
        let branch = repository
            .get("default_branch")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                format!(
                    "{} answered no default branch; set branch under its [[repo]]",
                    self.repo.name
                )
            })?
            .to_string();
        self.branch = Some(branch.clone());
        Ok(branch)
    }

    fn workflow(&mut self, gh: &impl Github) -> Result<String, Failure> {
        if let Some(workflow) = &self.workflow {
            return Ok(workflow.clone());
        }
        let wanted = self.repo.main_workflow.as_str();
        let resolved = if wanted.ends_with(".yml") || wanted.ends_with(".yaml") {
            wanted.to_string()
        } else {
            let list = gh.rest(&format!(
                "repos/{}/actions/workflows?per_page=100",
                self.repo.name
            ))?;
            let candidates: Vec<&str> = if wanted == Repo::default().main_workflow {
                DEFAULT_WORKFLOWS.to_vec()
            } else {
                vec![wanted]
            };
            list.get("workflows")
                .and_then(|v| v.as_array())
                .and_then(|workflows| {
                    candidates.iter().find_map(|candidate| {
                        workflows.iter().find(|w| {
                            w.get("name").and_then(|v| v.as_str()) == Some(candidate)
                                || w.get("path")
                                    .and_then(|v| v.as_str())
                                    .is_some_and(|path| path.ends_with(&format!("/{candidate}")))
                        })
                    })
                })
                .and_then(|w| w.get("id"))
                .and_then(|v| v.as_u64())
                .map(|id| id.to_string())
                .ok_or_else(|| {
                    format!(
                        "main_workflow `{wanted}` not found in {}; use the workflow name or file",
                        self.repo.name
                    )
                })?
        };
        self.workflow = Some(resolved.clone());
        Ok(resolved)
    }
}

const LOGGED_OUT: [&str; 2] = ["Active profile expired", "executable tsh failed"];

fn logged_out(failure: &Failure) -> bool {
    failure.kind() == crate::sources::failure::FailureKind::TimedOut
        || LOGGED_OUT
            .iter()
            .any(|said| failure.message().contains(said))
}

fn teleport_clusters(
    kube: &impl crate::sources::kube::Kube,
    read: &[Read],
) -> std::collections::HashMap<String, String> {
    if !read
        .iter()
        .any(|read| read.rollout.as_ref().is_err_and(logged_out))
    {
        return std::collections::HashMap::new();
    }
    kube.kubeconfig()
        .map(|json| crate::model::kubeconfig::teleport_clusters(&json))
        .unwrap_or_default()
}

pub struct DeploySource {
    deploy: crate::config::Deploy,
    pulls: Pulls,
}

impl DeploySource {
    pub fn new(repo: String, deploy: crate::config::Deploy) -> Self {
        Self {
            deploy,
            pulls: Pulls::new(repo),
        }
    }

    pub fn fetch(
        &mut self,
        gh: &impl Github,
        kube: &(impl crate::sources::kube::Kube + Sync),
        now: std::time::SystemTime,
    ) -> crate::model::deployed::Deployed {
        let envs = self.deploy.env.clone();
        let read: Vec<Read> = std::thread::scope(|scope| {
            let reading: Vec<_> = envs
                .iter()
                .map(|env| scope.spawn(move || read(kube, env)))
                .collect();
            reading
                .into_iter()
                .map(|thread| {
                    thread
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        });
        let shas: Vec<String> = read
            .iter()
            .filter_map(|read| read.rollout.as_ref().ok())
            .filter_map(|rollout| crate::model::deployed::sha_from_image(&rollout.image).ok())
            .collect();
        let commits: Vec<(&str, Option<u64>)> =
            shas.iter().map(|sha| (sha.as_str(), None)).collect();
        self.pulls.prefetch(gh, &commits, now);
        let clusters = teleport_clusters(kube, &read);
        let rows = envs
            .iter()
            .zip(read)
            .map(|(env, read)| {
                let mut row = self.row(gh, env, read, now);
                if row.error.as_ref().is_some_and(logged_out) {
                    row.teleport_cluster = clusters.get(&env.context).cloned();
                }
                row
            })
            .collect();
        crate::model::deployed::Deployed {
            system: self.deploy.system.clone(),
            rows,
        }
    }

    fn row(
        &mut self,
        gh: &impl Github,
        env: &crate::config::DeployEnv,
        read: Read,
        now: std::time::SystemTime,
    ) -> crate::model::deployed::Deployment {
        let mut row = crate::model::deployed::Deployment {
            env: env.name.clone(),
            target: format!("{} / {} / {}", env.context, env.namespace, env.deployment),
            context: env.context.clone(),
            namespace: env.namespace.clone(),
            argocd_app: env.argocd_app.clone(),
            ..Default::default()
        };
        let rollout = match read.rollout {
            Ok(rollout) => rollout,
            Err(err) => {
                row.error = Some(err);
                return row;
            }
        };
        row.image = Some(rollout.image.clone());
        match crate::model::deployed::sha_from_image(&rollout.image) {
            Ok(sha) => {
                row.pull = self.pulls.for_sha(gh, &sha, None, now);
                row.sha = Some(sha);
                row.fetched_at = Some(now);
            }
            Err(err) => row.error = Some(err.into()),
        }
        match read.pods {
            Ok(pods) => row.pods = pods,
            Err(err) => row.pods_error = Some(err),
        }
        row.health = crate::model::deployed::health(
            &rollout,
            row.pods_error.is_none().then_some(row.pods.as_slice()),
        );
        row.rollout = Some(rollout);
        row
    }
}

struct Read {
    rollout: Result<crate::model::deployed::Rollout, Failure>,
    pods: Result<Vec<crate::model::deployed::Pod>, Failure>,
}

fn read(kube: &impl crate::sources::kube::Kube, env: &crate::config::DeployEnv) -> Read {
    let rollout = kube
        .deployment(env)
        .and_then(|json| Ok(crate::model::deployed::parse_deployment(&json)?));
    let pods = match &rollout {
        Ok(rollout) => pods(kube, env, &rollout.selector),
        Err(_) => Ok(Vec::new()),
    };
    Read { rollout, pods }
}

fn pods(
    kube: &impl crate::sources::kube::Kube,
    env: &crate::config::DeployEnv,
    selector: &str,
) -> Result<Vec<crate::model::deployed::Pod>, Failure> {
    if selector.is_empty() {
        return Err("the deployment's selector has no matchLabels"
            .to_string()
            .into());
    }
    let json = kube.pods(env, selector)?;
    Ok(crate::model::deployed::parse_pods(&json)?)
}

fn query_value(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
