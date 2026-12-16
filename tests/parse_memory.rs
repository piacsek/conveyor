use conveyor::model::memory::{PodMemory, Sample, nrql, parse};

#[test]
fn each_pod_gets_its_samples_in_time_order_and_pods_sort_by_name() {
    let pods = parse(include_str!("fixtures/memory.json")).unwrap();

    assert_eq!(pods.len(), 2);
    assert_eq!(pods[0].pod, "api-7c9d8b6f5-m8w3z");
    assert_eq!(pods[1].pod, "api-7c9d8b6f5-x2k4q");
    assert_eq!(pods[0].samples[0], sample(1_800_000_000, 5550));
    assert_eq!(pods[0].samples[2], sample(1_800_000_120, 5750));
}

#[test]
fn a_bucket_without_a_sample_is_left_out() {
    let pods = parse(include_str!("fixtures/memory.json")).unwrap();

    assert_eq!(pods[1].samples.len(), 3);
}

#[test]
fn an_empty_answer_reads_as_no_pods() {
    assert_eq!(parse("[]"), Ok(Vec::<PodMemory>::new()));
}

#[test]
fn a_facet_given_as_a_list_names_the_pod_by_its_first_value() {
    let pods = parse(
        r#"[{"beginTimeSeconds": 60, "facet": ["api-1", "x"], "max.memoryWorkingSetUtilization": 12.345}]"#,
    )
    .unwrap();

    assert_eq!(pods[0].pod, "api-1");
    assert_eq!(pods[0].samples[0], sample(60, 1235));
}

#[test]
fn an_answer_that_is_not_a_list_says_so() {
    let err = parse(r#"{"error": "nope"}"#).unwrap_err();

    assert_eq!(
        err,
        "could not read New Relic's answer: expected a list of results"
    );
}

#[test]
fn the_query_names_the_cluster_namespace_and_container() {
    assert_eq!(
        nrql("acme-prod", "web", "api"),
        "SELECT max(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' AND namespaceName = 'web' AND containerName = 'api' FACET podName LIMIT MAX SINCE 1 hour ago TIMESERIES 1 minute"
    );
}

#[test]
fn without_a_namespace_the_query_leaves_the_namespace_out() {
    assert_eq!(
        nrql("acme-prod", "", "api"),
        "SELECT max(memoryWorkingSetUtilization) FROM K8sContainerSample WHERE clusterName = 'acme-prod' AND containerName = 'api' FACET podName LIMIT MAX SINCE 1 hour ago TIMESERIES 1 minute"
    );
}

#[test]
fn a_quote_or_a_backslash_in_a_value_is_escaped() {
    let query = nrql("acme's \\ prod", "web", "api");

    assert!(
        query.contains("clusterName = 'acme\\'s \\\\ prod' AND"),
        "{query}"
    );
}

fn sample(at: i64, hundredths: u32) -> Sample {
    Sample { at, hundredths }
}
