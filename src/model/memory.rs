use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Memory,
    Cpu,
}

impl Resource {
    pub const ALL: [Self; 2] = [Self::Memory, Self::Cpu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Memory => "Memory",
            Self::Cpu => "CPU",
        }
    }

    pub fn noun(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Cpu => "CPU",
        }
    }

    pub fn previous(self) -> Option<Self> {
        match self {
            Self::Memory => None,
            Self::Cpu => Some(Self::Memory),
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Memory => Some(Self::Cpu),
            Self::Cpu => None,
        }
    }

    fn attribute(self) -> &'static str {
        match self {
            Self::Memory => "memoryWorkingSetUtilization",
            Self::Cpu => "cpuCoresUtilization",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodMemory {
    pub pod: String,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub at: i64,
    pub hundredths: u32,
}

pub fn nrql(resource: Resource, cluster: &str, namespace: &str, deployment: &str) -> String {
    format!(
        "SELECT max({}) FROM K8sContainerSample WHERE clusterName = '{}' AND namespaceName = '{}' AND containerName = '{}' FACET podName LIMIT MAX SINCE 1 hour ago TIMESERIES 1 minute",
        resource.attribute(),
        quoted(cluster),
        quoted(namespace),
        quoted(deployment)
    )
}

pub(super) fn quoted(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

pub(super) fn results(json: &str) -> Result<Vec<Value>, String> {
    let unreadable = |why: &str| format!("could not read New Relic's answer: {why}");
    let mut value: Value =
        serde_json::from_str(json).map_err(|err| unreadable(&err.to_string()))?;
    if let Some(message) = value.pointer("/errors/0/message").and_then(Value::as_str) {
        return Err(message.to_string());
    }
    match value
        .pointer_mut("/actor/account/nrql/results")
        .map(Value::take)
    {
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(unreadable("expected actor.account.nrql.results")),
    }
}

pub fn parse(resource: Resource, json: &str) -> Result<Vec<PodMemory>, String> {
    let rows = results(json)?;
    let aggregate = format!("max.{}", resource.attribute());
    let mut pods: Vec<PodMemory> = Vec::new();
    for row in &rows {
        let (Some(pod), Some(at), Some(percent)) = (
            pod_name(row),
            row.get("beginTimeSeconds").and_then(Value::as_i64),
            row.get(&aggregate).and_then(Value::as_f64),
        ) else {
            continue;
        };
        let sample = Sample {
            at,
            hundredths: hundredths(percent),
        };
        match pods.iter_mut().find(|known| known.pod == pod) {
            Some(known) => known.samples.push(sample),
            None => pods.push(PodMemory {
                pod: pod.to_string(),
                samples: vec![sample],
            }),
        }
    }
    pods.sort_by(|a, b| a.pod.cmp(&b.pod));
    for pod in &mut pods {
        pod.samples.sort_by_key(|sample| sample.at);
    }
    Ok(pods)
}

pub const RUNNING_WITHIN_SECS: i64 = 180;

pub fn split_running(
    pods: &[PodMemory],
    read_at: SystemTime,
) -> (Vec<&PodMemory>, Vec<&PodMemory>) {
    let read_at = read_at.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    });
    pods.iter().partition(|pod| {
        pod.samples
            .iter()
            .any(|sample| sample.at >= read_at - RUNNING_WITHIN_SECS)
    })
}

pub(super) fn pod_name(row: &Value) -> Option<&str> {
    match row.get("facet") {
        Some(Value::String(name)) => Some(name),
        Some(Value::Array(names)) => names.first().and_then(Value::as_str),
        _ => row.get("podName").and_then(Value::as_str),
    }
}

fn hundredths(percent: f64) -> u32 {
    let scaled = (percent * 100.0).round().clamp(0.0, f64::from(u32::MAX));
    format!("{scaled:.0}").parse().unwrap_or_default()
}
