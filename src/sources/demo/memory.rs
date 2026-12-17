use std::time::SystemTime;

use serde_json::{Value, json};

const MINUTES: i64 = 60;
const DEPLOYED_AT: i64 = 22;
const REPLACED_AT: i64 = 24;
const PODS: [(&str, i64, i64); 5] = [
    ("7c9d8b6f5-x2k4q", DEPLOYED_AT, MINUTES),
    ("7c9d8b6f5-m8w3z", DEPLOYED_AT, MINUTES),
    ("7c9d8b6f5-p5n7c", DEPLOYED_AT, MINUTES),
    ("5f4e3d2c1-k7j6h", 0, REPLACED_AT),
    ("5f4e3d2c1-r2t9w", 0, REPLACED_AT),
];

const USAGE: [(&str, f64, f64); 3] = [
    ("api-5b8f7c6d94-hq4zt", 12.3, 41.2),
    ("api-5b8f7c6d94-m7wvn", 77.8, 88.1),
    ("api-7d9c6b5f48-x2k9p", 133.6, 96.9),
];

const REPLICASETS: [(&str, &str, f64, f64); 3] = [
    ("acme-staging", "api-7d9c6b5f48", 97.2, 61.0),
    ("acme-staging", "api-5b8f7c6d94", 98.4, 63.6),
    ("acme-prod", "api-6c4d9b7f85", 52.4, 88.3),
];

pub fn answer(now: SystemTime, query: &str) -> String {
    if query.starts_with("SELECT latest(") {
        return usage();
    }
    if query.starts_with("SELECT average(") {
        return replicasets(query);
    }
    let container = query
        .split_once("containerName = '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map_or("api", |(name, _)| name);
    let attribute = query
        .strip_prefix("SELECT max(")
        .and_then(|rest| rest.split_once(')'))
        .map_or("memoryWorkingSetUtilization", |(name, _)| name);
    let value = if attribute == "cpuCoresUtilization" {
        cpu
    } else {
        percent
    };
    let now = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));
    let start = now - now % 60 - MINUTES * 60;
    let rows: Vec<Value> = PODS
        .iter()
        .enumerate()
        .flat_map(|(index, (suffix, from, to))| {
            let pod = format!("{container}-{suffix}");
            (*from..*to).map(move |minute| {
                let at = start + minute * 60;
                json!({
                    "beginTimeSeconds": at,
                    "endTimeSeconds": at + 60,
                    "facet": pod,
                    "podName": pod,
                    format!("max.{attribute}"): value(index, minute),
                })
            })
        })
        .collect();
    json!({"actor": {"account": {"nrql": {"results": rows}}}}).to_string()
}

fn percent(pod: usize, minute: i64) -> f64 {
    let pod = pod as f64;
    let minute = minute as f64;
    let base = 38.0 + 11.0 * pod;
    let wave = (minute / (7.0 + 2.0 * pod)).sin() * (4.0 + pod);
    let climb = if pod == 2.0 { minute * 0.35 } else { 0.0 };
    ((base + wave + climb) * 10.0).round() / 10.0
}

fn cpu(pod: usize, minute: i64) -> f64 {
    let pod = pod as f64;
    let minute = minute as f64;
    let base = 22.0 + 14.0 * pod;
    let wave = (minute / (5.0 + 3.0 * pod)).sin() * (6.0 + 2.0 * pod);
    let burst = if pod == 1.0 && (38.0..46.0).contains(&minute) {
        90.0
    } else {
        0.0
    };
    ((base + wave + burst) * 10.0).round() / 10.0
}

fn usage() -> String {
    let rows: Vec<Value> = USAGE
        .iter()
        .map(|(pod, cpu, memory)| {
            json!({
                "facet": pod,
                "podName": pod,
                "latest.cpuCoresUtilization": cpu,
                "latest.memoryWorkingSetUtilization": memory,
            })
        })
        .collect();
    json!({"actor": {"account": {"nrql": {"results": rows}}}}).to_string()
}

fn replicasets(query: &str) -> String {
    let rows: Vec<Value> = REPLICASETS
        .iter()
        .filter(|(cluster, ..)| {
            query.contains(&format!("clusterName = '{cluster}'"))
                && query.contains("containerName = 'api'")
        })
        .map(|(_, replicaset, cpu, memory)| {
            json!({
                "facet": ["api", replicaset],
                "average.cpuCoresUtilization": cpu,
                "average.memoryWorkingSetUtilization": memory,
            })
        })
        .collect();
    json!({"actor": {"account": {"nrql": {"results": rows}}}}).to_string()
}
