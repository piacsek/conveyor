use conveyor::model::usage::{
    PodUsage, ReplicaSetUsage, nrql, parse, parse_replicasets, replicaset_nrql,
};

#[test]
fn the_query_asks_the_latest_cpu_and_memory_of_each_pod_in_the_last_3_minutes() {
    assert_eq!(
        nrql("acme-prod", "web", "api"),
        "SELECT latest(cpuCoresUtilization), latest(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' AND namespaceName = 'web' AND containerName = 'api' FACET podName LIMIT MAX SINCE 3 minutes ago"
    );
}

#[test]
fn the_query_quotes_its_values() {
    assert!(nrql("it's", "w", "a").contains("clusterName = 'it\\'s'"));
}

#[test]
fn each_pod_reads_its_values_rounded_to_whole_percents() {
    let pods = parse(&answer(
        r#"[{"facet": "api-1", "podName": "api-1", "latest.cpuCoresUtilization": 133.6, "latest.memoryWorkingSetUtilization": 69.5},
            {"facet": "api-2", "podName": "api-2", "latest.cpuCoresUtilization": 12.4, "latest.memoryWorkingSetUtilization": 41.0}]"#,
    ))
    .unwrap();

    assert_eq!(pods.len(), 2);
    assert_eq!(pods[0], usage("api-1", Some(134), Some(70)));
    assert_eq!(pods[1], usage("api-2", Some(12), Some(41)));
}

#[test]
fn a_null_value_reads_as_none() {
    let pods = parse(&answer(
        r#"[{"facet": "api-1", "latest.cpuCoresUtilization": null, "latest.memoryWorkingSetUtilization": 41.0}]"#,
    ))
    .unwrap();

    assert_eq!(pods[0], usage("api-1", None, Some(41)));
}

#[test]
fn a_negative_value_reads_as_0() {
    let pods = parse(&answer(
        r#"[{"facet": "api-1", "latest.cpuCoresUtilization": -0.7, "latest.memoryWorkingSetUtilization": -0.4}]"#,
    ))
    .unwrap();

    assert_eq!(pods[0], usage("api-1", Some(0), Some(0)));
}

#[test]
fn a_new_relic_error_is_its_message() {
    assert_eq!(
        parse(r#"{"errors": [{"message": "bad NRQL"}]}"#),
        Err("bad NRQL".to_string())
    );
}

#[test]
fn an_answer_without_the_results_path_says_so() {
    assert_eq!(
        parse(r#"{"actor": null}"#),
        Err("could not read New Relic's answer: expected actor.account.nrql.results".to_string())
    );
}

#[test]
fn the_replicaset_query_asks_the_average_cpu_and_memory_of_each_replicaset_in_the_last_3_minutes() {
    assert_eq!(
        replicaset_nrql("acme-prod", "web", "it's"),
        "SELECT average(cpuCoresUtilization), average(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' AND namespaceName = 'web' AND containerName = 'it\\'s' FACET deploymentName, replicasetName LIMIT MAX SINCE 3 minutes ago"
    );
}

#[test]
fn each_replicaset_reads_its_averages_rounded_to_whole_percents() {
    let sets = parse_replicasets(&answer(
        r#"[{"facet": ["api", "api-7d9c6b5f48"], "average.cpuCoresUtilization": 133.6, "average.memoryWorkingSetUtilization": 84.5},
            {"facet": ["api", "api-5b8f7c6d94"], "average.cpuCoresUtilization": null, "average.memoryWorkingSetUtilization": -0.4}]"#,
    ))
    .unwrap();

    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0], replicaset("api-7d9c6b5f48", Some(134), Some(85)));
    assert_eq!(sets[1], replicaset("api-5b8f7c6d94", None, Some(0)));
}

#[test]
fn a_replicaset_answer_with_an_error_is_its_message() {
    assert_eq!(
        parse_replicasets(r#"{"errors": [{"message": "bad NRQL"}]}"#),
        Err("bad NRQL".to_string())
    );
}

fn answer(rows: &str) -> String {
    format!(r#"{{"actor": {{"account": {{"nrql": {{"results": {rows}}}}}}}}}"#)
}

fn usage(pod: &str, cpu: Option<u32>, memory: Option<u32>) -> PodUsage {
    PodUsage {
        pod: pod.to_string(),
        cpu,
        memory,
    }
}

fn replicaset(name: &str, cpu: Option<u32>, memory: Option<u32>) -> ReplicaSetUsage {
    ReplicaSetUsage {
        replicaset: name.to_string(),
        cpu,
        memory,
    }
}
