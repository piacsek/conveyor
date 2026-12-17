use std::time::SystemTime;

use serde_json::{Value, json};

const PODS: [&str; 3] = ["7c9d8b6f5-x2k4q", "7c9d8b6f5-m8w3z", "7c9d8b6f5-p5n7c"];
const MINUTES: i64 = 60;

pub fn answer(now: SystemTime, query: &str) -> String {
    let container = query
        .split_once("containerName = '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map_or("api", |(name, _)| name);
    let now = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));
    let start = now - now % 60 - MINUTES * 60;
    let rows: Vec<Value> = PODS
        .iter()
        .enumerate()
        .flat_map(|(index, suffix)| {
            let pod = format!("{container}-{suffix}");
            (0..MINUTES).map(move |minute| {
                let at = start + minute * 60;
                json!({
                    "beginTimeSeconds": at,
                    "endTimeSeconds": at + 60,
                    "facet": pod,
                    "podName": pod,
                    "max.memoryWorkingSetUtilization": percent(index, minute),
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
