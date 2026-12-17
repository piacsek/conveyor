use std::time::SystemTime;

use crate::model::builds::PullRef;
use crate::model::prs::parse_timestamp;
use crate::sources::failure::Failure;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deployment {
    pub env: String,
    pub image: Option<String>,
    pub sha: Option<String>,
    pub pull: Option<PullRef>,
    pub error: Option<Failure>,
    pub fetched_at: Option<SystemTime>,
    pub target: String,
    pub context: String,
    pub namespace: String,
    pub health: Health,
    pub rollout: Option<Rollout>,
    pub pods: Vec<Pod>,
    pub pods_error: Option<Failure>,
    pub argocd_app: Option<String>,
    pub deployment: String,
    pub newrelic_cluster: Option<String>,
    pub teleport: Option<crate::model::kubeconfig::Teleport>,
}

const LOGGED_OUT: [&str; 2] = ["Active profile expired", "executable tsh failed"];

fn logged_out(failure: &Failure) -> bool {
    failure.kind() == crate::sources::failure::FailureKind::TimedOut
        || LOGGED_OUT
            .iter()
            .any(|said| failure.message().contains(said))
}

impl Deployment {
    pub fn kube_cluster(&self) -> Option<&str> {
        self.teleport
            .as_ref()
            .map(|teleport| teleport.kube_cluster.as_str())
    }

    pub fn logged_out(&self) -> bool {
        self.error.as_ref().is_some_and(logged_out)
    }

    pub fn replica_set(&self) -> Option<&str> {
        let sha = self.sha.as_deref()?;
        self.pods
            .iter()
            .filter(|pod| pod.sha.as_deref() == Some(sha))
            .max_by_key(|pod| pod.started_at)?
            .name
            .rsplit_once('-')
            .map(|(set, _)| set)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comparison {
    Behind {
        by: usize,
        since: Option<SystemTime>,
    },
    Newer,
    OffBranch,
    TooFar,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deployed {
    pub system: String,
    pub rows: Vec<Deployment>,
}

pub fn sha_from_image(image: &str) -> Result<String, String> {
    let (_, tag) = image
        .rsplit_once(':')
        .filter(|(repo, _)| !repo.contains('@'))
        .ok_or_else(|| format!("unexpected image tag in `{image}`: no tag"))?;
    let candidate = tag.rsplit('-').next().unwrap_or(tag);
    if candidate.len() == 40 && candidate.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(candidate.to_string())
    } else {
        Err(format!(
            "unexpected image tag `{tag}`: expected a 40-hex commit sha"
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Condition {
    pub kind: String,
    pub status: String,
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rollout {
    pub image: String,
    pub selector: String,
    pub desired: u64,
    pub updated: u64,
    pub ready: u64,
    pub available: u64,
    pub replicas: u64,
    pub paused: bool,
    pub generation: u64,
    pub observed_generation: u64,
    pub conditions: Vec<Condition>,
}

impl Rollout {
    pub fn rolling_out(&self, pods: &[Pod]) -> Option<(u64, u64)> {
        let template = sha_from_image(&self.image).ok();
        let crashing = template.is_some() && failing(pods).any(|pod| pod.sha == template);
        let behind = self.observed_generation < self.generation
            || self.updated < self.desired
            || self.replicas > self.updated
            || (self.available < self.updated && !crashing);
        let held = self.done(pods)
            || self.paused
            || self.stalled()
            || self
                .conditions
                .iter()
                .any(|c| c.reason == "DeploymentPaused");
        (behind && !held).then_some((self.updated.min(self.desired), self.desired))
    }

    fn done(&self, pods: &[Pod]) -> bool {
        let Some(finished) = self.conditions.iter().find(|condition| {
            condition.kind == "Progressing" && condition.reason == "NewReplicaSetAvailable"
        }) else {
            return false;
        };
        let owners: Vec<&str> = pods
            .iter()
            .filter(|pod| live(pod))
            .filter_map(|pod| pod.owner.as_deref())
            .collect();
        let current = match replica_set_named(&finished.message) {
            Some(name) if !owners.is_empty() => owners.contains(&name),
            _ => self.available > 0,
        };
        self.observed_generation >= self.generation && self.replicas == self.updated && current
    }

    fn stalled(&self) -> bool {
        self.conditions.iter().any(|condition| {
            condition.kind == "Progressing"
                && condition.status == "False"
                && condition.reason == "ProgressDeadlineExceeded"
        })
    }

    fn is(&self, kind: &str, status: &str) -> bool {
        self.conditions
            .iter()
            .any(|condition| condition.kind == kind && condition.status == status)
    }
}

fn replica_set_named(message: &str) -> Option<&str> {
    let (_, rest) = message.split_once("ReplicaSet \"")?;
    let (name, _) = rest.split_once('"')?;
    Some(name)
}

pub fn parse_deployment(json: &str) -> Result<Rollout, String> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|err| format!("unexpected kubectl output for the deployment: {err}"))?;
    let image = value
        .pointer("/spec/template/spec/containers/0/image")
        .and_then(|v| v.as_str())
        .ok_or("the deployment has no container image")?
        .to_string();
    let count = |path: &str| value.pointer(path).and_then(|v| v.as_u64()).unwrap_or(0);
    Ok(Rollout {
        image,
        selector: selector(&value),
        desired: count("/spec/replicas"),
        updated: count("/status/updatedReplicas"),
        ready: count("/status/readyReplicas"),
        available: count("/status/availableReplicas"),
        replicas: count("/status/replicas"),
        paused: value
            .pointer("/spec/paused")
            .and_then(|v| v.as_bool())
            .unwrap_or_default(),
        generation: count("/metadata/generation"),
        observed_generation: count("/status/observedGeneration"),
        conditions: value
            .pointer("/status/conditions")
            .and_then(|v| v.as_array())
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|condition| Condition {
                kind: text(condition, "type"),
                status: text(condition, "status"),
                reason: text(condition, "reason"),
                message: text(condition, "message"),
            })
            .collect(),
    })
}

fn selector(deployment: &serde_json::Value) -> String {
    let mut labels: Vec<String> = deployment
        .pointer("/spec/selector/matchLabels")
        .and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| Some(format!("{key}={}", value.as_str()?)))
        .collect();
    labels.sort();
    labels.join(",")
}

fn text(node: &serde_json::Value, key: &str) -> String {
    node.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Waiting {
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LastExit {
    pub reason: String,
    pub exit_code: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pod {
    pub name: String,
    pub phase: String,
    pub ready: bool,
    pub restarts: u64,
    pub started_at: Option<SystemTime>,
    pub sha: Option<String>,
    pub waiting: Option<Waiting>,
    pub stuck: Option<String>,
    pub last_exit: Option<LastExit>,
    pub terminating: bool,
    pub owner: Option<String>,
}

impl Pod {
    pub fn finished(&self) -> bool {
        matches!(self.phase.as_str(), "Failed" | "Succeeded")
    }
}

pub fn parse_pods(json: &str) -> Result<Vec<Pod>, String> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|err| format!("unexpected kubectl output for the pods: {err}"))?;
    let mut pods: Vec<Pod> = value
        .get("items")
        .and_then(|v| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(parse_pod)
        .collect();
    pods.sort_by_key(
        |pod| match (pod.finished() || pod.terminating, &pod.stuck, pod.ready) {
            (true, _, _) => 3,
            (false, Some(_), _) => 0,
            (false, None, false) => 1,
            (false, None, true) => 2,
        },
    );

    Ok(pods)
}

fn pod_condition<'a>(pod: &'a serde_json::Value, kind: &str) -> Option<&'a serde_json::Value> {
    pod.pointer("/status/conditions")?
        .as_array()?
        .iter()
        .find(|condition| text(condition, "type") == kind)
}

fn waiting_reason(container: &serde_json::Value) -> Option<&str> {
    container
        .pointer("/state/waiting/reason")
        .and_then(|v| v.as_str())
}

fn restarting(container: &serde_json::Value) -> bool {
    container.get("ready").and_then(|v| v.as_bool()) != Some(true)
        && container
            .get("restartCount")
            .and_then(|v| v.as_u64())
            .is_some_and(|restarts| restarts > 0)
        && container.pointer("/lastState/terminated").is_some()
}

fn parse_pod(pod: &serde_json::Value) -> Pod {
    let containers: Vec<&serde_json::Value> = ["initContainerStatuses", "containerStatuses"]
        .iter()
        .filter_map(|key| pod.pointer(&format!("/status/{key}"))?.as_array())
        .flatten()
        .collect();
    let backing_off = containers
        .iter()
        .find(|container| waiting_reason(container).is_some_and(|reason| STUCK.contains(&reason)));
    let restarting = containers.iter().find(|container| restarting(container));
    let culprit = backing_off.or(restarting).or_else(|| {
        containers
            .iter()
            .find(|container| waiting_reason(container).is_some())
    });
    let stuck = backing_off
        .and_then(|container| waiting_reason(container))
        .map(str::to_string)
        .or_else(|| restarting.map(|_| "restarting".to_string()));
    let unschedulable = pod_condition(pod, "PodScheduled").filter(|condition| {
        text(condition, "status") == "False" && text(condition, "reason") == "Unschedulable"
    });
    let stuck = stuck.or_else(|| unschedulable.map(|_| "Unschedulable".to_string()));
    Pod {
        name: pod
            .pointer("/metadata/name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        phase: pod
            .pointer("/status/phase")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        ready: match pod_condition(pod, "Ready") {
            Some(condition) => text(condition, "status") == "True",
            None => pod
                .pointer("/status/containerStatuses")
                .and_then(|v| v.as_array())
                .is_some_and(|all| {
                    !all.is_empty()
                        && all
                            .iter()
                            .all(|c| c.get("ready").and_then(|v| v.as_bool()) == Some(true))
                }),
        },
        restarts: containers
            .iter()
            .filter_map(|container| container.get("restartCount")?.as_u64())
            .sum(),
        started_at: pod
            .pointer("/status/startTime")
            .and_then(|v| v.as_str())
            .and_then(parse_timestamp),
        sha: pod
            .pointer("/spec/containers/0/image")
            .and_then(|v| v.as_str())
            .and_then(|image| sha_from_image(image).ok()),
        waiting: culprit
            .and_then(|container| container.pointer("/state/waiting"))
            .or(unschedulable)
            .map(|waiting| Waiting {
                reason: text(waiting, "reason"),
                message: text(waiting, "message"),
            }),
        stuck,
        last_exit: culprit.and_then(|container| {
            let terminated = container.pointer("/lastState/terminated")?;
            Some(LastExit {
                reason: text(terminated, "reason"),
                exit_code: terminated.get("exitCode")?.as_i64()?,
            })
        }),
        terminating: pod.pointer("/metadata/deletionTimestamp").is_some(),
        owner: pod
            .pointer("/metadata/ownerReferences")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .find(|owner| text(owner, "kind") == "ReplicaSet")
            .map(|owner| text(owner, "name")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Health {
    #[default]
    Unknown,
    Healthy,
    Unread,
    Warning(String),
    Alert(String),
}

const STUCK: [&str; 7] = [
    "CrashLoopBackOff",
    "ImagePullBackOff",
    "ErrImagePull",
    "CreateContainerConfigError",
    "CreateContainerError",
    "RunContainerError",
    "InvalidImageName",
];

pub fn health(rollout: &Rollout, pods_read: Option<&[Pod]>) -> Health {
    let available = format!("{} of {} available", rollout.available, rollout.desired);
    if rollout.desired > 0 && rollout.available == 0 {
        return Health::Alert(available);
    }
    if !rollout.is("Available", "True") {
        return Health::Warning(available);
    }
    let pods = pods_read.unwrap_or_default();
    let live = pods.iter().filter(|pod| live(pod)).count();
    let stuck: Vec<&str> = failing(pods)
        .filter_map(|pod| pod.stuck.as_deref())
        .collect();
    if let Some(first) = stuck.first() {
        let reason = if stuck.iter().all(|reason| reason == first) {
            first
        } else {
            "stuck"
        };
        return Health::Warning(format!("{} of {live} pods {reason}", stuck.len()));
    }
    if rollout.stalled() {
        return Health::Warning("rollout stalled".to_string());
    }
    if rollout.is("ReplicaFailure", "True") {
        return Health::Warning("replicas cannot be created".to_string());
    }
    match pods_read {
        Some(_) => Health::Healthy,
        None => Health::Unread,
    }
}

fn live(pod: &Pod) -> bool {
    !pod.terminating && !pod.finished()
}

fn failing(pods: &[Pod]) -> impl Iterator<Item = &Pod> {
    pods.iter().filter(|pod| live(pod) && pod.stuck.is_some())
}
