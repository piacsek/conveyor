use conveyor::config::{Config, Newrelic};
use conveyor::model::memory::Resource;
use conveyor::sources::demo::{self, Demo};
use conveyor::sources::newrelic::read_usage;

#[test]
fn the_demo_reads_an_hour_of_memory_for_three_pods_of_the_deployment() {
    let pods = read_usage(&Demo, Resource::Memory, 1, "acme-prod", "worker", "worker").unwrap();

    assert_eq!(pods.len(), 3);
    assert!(pods[0].pod.starts_with("worker-"), "{:?}", pods[0].pod);
    assert_eq!(pods[0].samples.len(), 60);
}

#[test]
fn the_demo_reads_an_hour_of_cpu_with_a_pod_bursting_past_its_limit() {
    let pods = read_usage(&Demo, Resource::Cpu, 1, "acme-prod", "worker", "worker").unwrap();

    assert_eq!(pods.len(), 3);
    assert_eq!(pods[0].samples.len(), 60);
    let highest = pods
        .iter()
        .flat_map(|pod| pod.samples.iter().map(|sample| sample.hundredths))
        .max()
        .unwrap();
    assert!(highest > 10_000, "{highest}");
}

#[test]
fn the_demo_names_its_own_account_and_clusters() {
    let user = Config {
        newrelic: Newrelic {
            account_id: Some(42),
        },
        ..Config::default()
    };

    let config = demo::config(user);

    assert_eq!(config.newrelic.account_id, Some(1_000_001));
    let envs = &config.repo[0].deploy[0].env;
    assert_eq!(envs[0].newrelic_cluster, None);
    assert_eq!(envs[2].newrelic_cluster.as_deref(), Some("acme-prod"));
}
