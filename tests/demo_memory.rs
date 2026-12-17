use conveyor::config::{Config, Newrelic};
use conveyor::events;
use conveyor::model::memory::{Resource, split_running};
use conveyor::sources::demo::{self, Demo};
use conveyor::sources::newrelic::{read_pod_usage, read_replicasets, read_usage};

#[test]
fn the_demo_reads_an_hour_of_memory_for_three_pods_of_the_deployment() {
    let pods = read_usage(&Demo, Resource::Memory, 1, "acme-prod", "worker", "worker").unwrap();

    let (running, _) = split_running(&pods, events::now());
    assert_eq!(running.len(), 3);
    assert!(
        running[0].pod.starts_with("worker-"),
        "{:?}",
        running[0].pod
    );
    assert_eq!(running[0].samples.len(), 38);
}

#[test]
fn the_demo_replaced_two_pods_of_an_older_deploy_during_the_hour() {
    let pods = read_usage(&Demo, Resource::Memory, 1, "acme-prod", "worker", "worker").unwrap();

    let (running, replaced) = split_running(&pods, events::now());
    assert_eq!(replaced.len(), 2);
    assert_eq!(replaced[0].samples.len(), 24);
    assert_eq!(replaced[1].samples.len(), 24);
    assert!(
        replaced[0].pod.starts_with("worker-5f4e3d2c1-"),
        "{:?}",
        replaced[0].pod
    );
    assert!(
        running[0].pod.starts_with("worker-7c9d8b6f5-"),
        "{:?}",
        running[0].pod
    );
    assert_eq!(
        running[0].samples[0].at - replaced[0].samples[0].at,
        22 * 60
    );
}

#[test]
fn the_demo_reads_an_hour_of_cpu_with_a_pod_bursting_past_its_limit() {
    let pods = read_usage(&Demo, Resource::Cpu, 1, "acme-prod", "worker", "worker").unwrap();

    let (running, _) = split_running(&pods, events::now());
    assert_eq!(running.len(), 3);
    assert_eq!(running[0].samples.len(), 38);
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

#[test]
fn the_demo_answers_the_usage_of_its_staging_pods_across_the_colour_bands() {
    let pods = read_pod_usage(&Demo, 1, "acme-staging", "api", "api").unwrap();

    assert_eq!(pods.len(), 3);
    assert_eq!(pods[0].pod, "api-5b8f7c6d94-hq4zt");
    assert_eq!(pods[0].cpu, Some(12));
    assert_eq!(pods[0].memory, Some(41));
    assert_eq!(pods[1].pod, "api-5b8f7c6d94-m7wvn");
    assert_eq!(pods[1].cpu, Some(78));
    assert_eq!(pods[1].memory, Some(88));
    assert_eq!(pods[2].pod, "api-7d9c6b5f48-x2k9p");
    assert_eq!(pods[2].cpu, Some(134));
    assert_eq!(pods[2].memory, Some(97));
}

#[test]
fn the_demo_runs_staging_hot_on_cpu_in_its_current_replicaset_only() {
    let sets = read_replicasets(&Demo, 1, "acme-staging", "api", "api").unwrap();

    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0].replicaset, "api-7d9c6b5f48");
    assert_eq!(sets[0].cpu, Some(97));
    assert_eq!(sets[0].memory, Some(61));
    assert_eq!(sets[1].replicaset, "api-5b8f7c6d94");
    assert_eq!(sets[1].cpu, Some(98));
    assert_eq!(sets[1].memory, Some(64));
}

#[test]
fn the_demo_runs_prod_hot_on_memory() {
    let sets = read_replicasets(&Demo, 1, "acme-prod", "api", "api").unwrap();

    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].replicaset, "api-6c4d9b7f85");
    assert_eq!(sets[0].cpu, Some(52));
    assert_eq!(sets[0].memory, Some(88));
}
