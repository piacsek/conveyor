use serde_json::Value;

use super::memory::{pod_name, quoted, results};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodUsage {
    pub pod: String,
    pub cpu: Option<u32>,
    pub memory: Option<u32>,
}

const CPU: &str = "cpuCoresUtilization";
const MEMORY: &str = "memoryWorkingSetUtilization";

pub fn nrql(cluster: &str, namespace: &str, deployment: &str) -> String {
    format!(
        "SELECT latest({CPU}), latest({MEMORY}) FROM K8sContainerSample WHERE clusterName = '{}' AND namespaceName = '{}' AND containerName = '{}' FACET podName LIMIT MAX SINCE 3 minutes ago",
        quoted(cluster),
        quoted(namespace),
        quoted(deployment)
    )
}

pub fn parse(json: &str) -> Result<Vec<PodUsage>, String> {
    Ok(results(json)?
        .iter()
        .filter_map(|row| {
            Some(PodUsage {
                pod: pod_name(row)?.to_string(),
                cpu: percent(row, &format!("latest.{CPU}")),
                memory: percent(row, &format!("latest.{MEMORY}")),
            })
        })
        .collect())
}

fn percent(row: &Value, key: &str) -> Option<u32> {
    let value = row.get(key)?.as_f64()?;
    let rounded = value.round();
    if rounded <= 0.0 {
        return Some(0);
    }
    format!("{:.0}", rounded.min(f64::from(u32::MAX)))
        .parse()
        .ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicaSetUsage {
    pub replicaset: String,
    pub cpu: Option<u32>,
    pub memory: Option<u32>,
}

pub fn replicaset_nrql(cluster: &str, namespace: &str, deployment: &str) -> String {
    format!(
        "SELECT average({CPU}), average({MEMORY}) FROM K8sContainerSample WHERE clusterName = '{}' AND namespaceName = '{}' AND containerName = '{}' FACET deploymentName, replicasetName LIMIT MAX SINCE 3 minutes ago",
        quoted(cluster),
        quoted(namespace),
        quoted(deployment)
    )
}

pub fn parse_replicasets(json: &str) -> Result<Vec<ReplicaSetUsage>, String> {
    Ok(results(json)?
        .iter()
        .filter_map(|row| {
            Some(ReplicaSetUsage {
                replicaset: row.pointer("/facet/1")?.as_str()?.to_string(),
                cpu: percent(row, &format!("average.{CPU}")),
                memory: percent(row, &format!("average.{MEMORY}")),
            })
        })
        .collect())
}
