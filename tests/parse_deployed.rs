mod support;

use conveyor::model::deployed::{
    Comparison, Health, Pod, Rollout, health, parse_compare, parse_deployment, parse_pods,
};
use conveyor::model::prs::parse_timestamp;
use support::condition;

const DEPLOYMENT: &str = include_str!("fixtures/deployment.json");
const PODS: &str = include_str!("fixtures/pods.json");
const COMPARE: &str = include_str!("fixtures/compare.json");
const COMPARE_DIVERGED: &str = include_str!("fixtures/compare-diverged.json");

#[test]
fn a_sha_on_the_branch_is_behind_by_what_github_counts_since_the_oldest_commit_it_lacks() {
    let comparison = parse_compare(&serde_json::from_str(COMPARE).unwrap());

    assert_eq!(
        comparison,
        Ok(Comparison::Behind {
            by: 40,
            since: parse_timestamp("2026-11-17T16:56:52Z"),
        })
    );
}

#[test]
fn a_sha_that_diverged_from_the_branch_is_off_it() {
    let comparison = parse_compare(&serde_json::from_str(COMPARE_DIVERGED).unwrap());

    assert_eq!(comparison, Ok(Comparison::OffBranch));
}

#[test]
fn a_sha_newer_than_the_build_it_is_compared_with_is_newer_not_off_the_branch() {
    let comparison = parse_compare(&serde_json::json!({
        "status": "behind",
        "ahead_by": 0,
        "behind_by": 2,
        "commits": [],
    }));

    assert_eq!(comparison, Ok(Comparison::Newer));
}

#[test]
fn the_sha_at_the_head_of_the_branch_is_behind_by_nothing() {
    let comparison = parse_compare(&serde_json::json!({
        "status": "identical",
        "ahead_by": 0,
        "behind_by": 0,
        "commits": [],
    }));

    assert_eq!(comparison, Ok(Comparison::Behind { by: 0, since: None }));
}

#[test]
fn a_comparison_without_a_status_is_an_error() {
    let comparison = parse_compare(&serde_json::json!({"message": "Not Found"}));

    assert_eq!(
        comparison,
        Err("unexpected comparison from GitHub: no status".to_string())
    );
}

#[test]
fn a_deployment_gives_its_image_selector_replica_counts_and_conditions() {
    let rollout = parse_deployment(DEPLOYMENT).unwrap();

    assert_eq!(
        rollout.image,
        "ghcr.io/acme/api:8c1f2a7d4e9b01c35f6a7b8c9d0e1f2a3b4c5d6e"
    );
    assert_eq!(
        rollout.selector,
        "app.kubernetes.io/instance=api,app.kubernetes.io/name=api"
    );
    assert_eq!(rollout.desired, 2);
    assert_eq!(rollout.updated, 1);
    assert_eq!(rollout.ready, 2);
    assert_eq!(rollout.available, 2);
    assert_eq!(rollout.conditions.len(), 2);
    assert_eq!(rollout.conditions[0].kind, "Available");
    assert_eq!(rollout.conditions[0].status, "True");
    assert_eq!(rollout.conditions[1].kind, "Progressing");
    assert_eq!(rollout.conditions[1].status, "False");
    assert_eq!(rollout.conditions[1].reason, "ProgressDeadlineExceeded");
    assert_eq!(
        rollout.conditions[1].message,
        "ReplicaSet \"api-7d9c6b5f48\" has timed out progressing."
    );
}

#[test]
fn pods_parse_problems_first_with_the_waiting_reason_and_the_last_exit() {
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(pods.len(), 3);
    let crashing = &pods[0];
    assert_eq!(crashing.name, "api-7d9c6b5f48-x2k9p");
    assert_eq!(crashing.phase, "Running");
    assert!(!crashing.ready);
    assert_eq!(crashing.restarts, 7);
    assert_eq!(crashing.started_at, parse_timestamp("2026-11-09T10:21:40Z"));
    assert_eq!(
        crashing.sha.as_deref(),
        Some("8c1f2a7d4e9b01c35f6a7b8c9d0e1f2a3b4c5d6e")
    );
    let waiting = crashing.waiting.as_ref().unwrap();
    assert_eq!(waiting.reason, "CrashLoopBackOff");
    assert!(
        waiting.message.starts_with("back-off 5m0s"),
        "{}",
        waiting.message
    );
    let last_exit = crashing.last_exit.as_ref().unwrap();
    assert_eq!(last_exit.reason, "OOMKilled");
    assert_eq!(last_exit.exit_code, 137);
    assert!(!crashing.terminating);
    assert_eq!(pods[1].name, "api-5b8f7c6d94-hq4zt");
    assert!(pods[1].ready);
    assert_eq!(pods[1].restarts, 0);
    assert_eq!(pods[1].waiting, None);
    assert_eq!(pods[1].last_exit, None);
    assert_eq!(
        pods[1].sha.as_deref(),
        Some("4e9b01c3a7d2f5e68b9c0d1e2f3a4b5c6d7e8f90")
    );
    assert_eq!(pods[2].name, "api-5b8f7c6d94-m7wvn");
}

#[test]
fn a_crashlooping_pod_under_an_available_deployment_is_a_warning() {
    let rollout = parse_deployment(DEPLOYMENT).unwrap();
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("1 of 3 pods CrashLoopBackOff".to_string())
    );
}

#[test]
fn a_deployment_that_is_not_available_is_an_alert_whatever_its_pods_say() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.available = 0;
    rollout.conditions[0].status = "False".to_string();
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Alert("0 of 2 available".to_string())
    );
    assert_eq!(
        health(&rollout, None),
        Health::Alert("0 of 2 available".to_string())
    );
}

#[test]
fn an_available_deployment_whose_pods_were_not_read_is_unread() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();

    assert_eq!(health(&rollout, None), Health::Unread);
}

#[test]
fn a_rollout_past_its_progress_deadline_is_a_warning_even_without_a_stuck_pod() {
    let rollout = parse_deployment(DEPLOYMENT).unwrap();
    let pods: Vec<Pod> = parse_pods(PODS)
        .unwrap()
        .into_iter()
        .filter(|pod| pod.waiting.is_none())
        .collect();

    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("rollout stalled".to_string())
    );
    assert_eq!(
        health(&rollout, None),
        Health::Warning("rollout stalled".to_string())
    );
}

#[test]
fn a_terminating_pod_never_counts_towards_health() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();
    let mut pods = parse_pods(PODS).unwrap();
    pods[0].terminating = true;

    assert_eq!(health(&rollout, Some(&pods)), Health::Healthy);
}

#[test]
fn a_deployment_scaled_to_zero_is_healthy() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.desired = 0;
    rollout.available = 0;
    rollout.conditions[1].status = "True".to_string();

    assert_eq!(health(&rollout, Some(&[])), Health::Healthy);
}

#[test]
fn a_pod_caught_running_between_crashes_is_still_stuck() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();
    let pods = parse_pods(
        &serde_json::json!({"items": [{
            "metadata": {"name": "api-1"},
            "status": {"phase": "Running", "containerStatuses": [{
                "ready": false,
                "restartCount": 3,
                "state": {"running": {}},
                "lastState": {"terminated": {"exitCode": 1, "reason": "Error"}}
            }]}
        }]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(pods[0].stuck.as_deref(), Some("restarting"));
    assert_eq!(
        pods[0].last_exit.as_ref().map(|exit| exit.exit_code),
        Some(1)
    );
    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("1 of 1 pods restarting".to_string())
    );
}

#[test]
fn a_pod_is_judged_by_its_stuck_container_not_its_first_waiting_one() {
    let pods = parse_pods(
        &serde_json::json!({"items": [{
            "metadata": {"name": "api-1"},
            "status": {"phase": "Pending", "containerStatuses": [
                {"ready": false, "restartCount": 0,
                 "state": {"waiting": {"reason": "ContainerCreating"}}},
                {"ready": false, "restartCount": 4,
                 "state": {"waiting": {"reason": "CrashLoopBackOff", "message": "back-off 40s"}},
                 "lastState": {"terminated": {"exitCode": 2, "reason": "Error"}}}
            ]}
        }]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(pods[0].stuck.as_deref(), Some("CrashLoopBackOff"));
    assert_eq!(
        pods[0]
            .waiting
            .as_ref()
            .map(|waiting| waiting.reason.as_str()),
        Some("CrashLoopBackOff")
    );
    assert_eq!(
        pods[0].last_exit.as_ref().map(|exit| exit.exit_code),
        Some(2)
    );
}

#[test]
fn pods_stuck_for_different_reasons_are_counted_without_naming_one() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();
    let pods = [
        Pod {
            stuck: Some("CrashLoopBackOff".to_string()),
            ..Pod::default()
        },
        Pod {
            stuck: Some("ImagePullBackOff".to_string()),
            ..Pod::default()
        },
        Pod {
            phase: "Failed".to_string(),
            ..Pod::default()
        },
        Pod {
            phase: "Succeeded".to_string(),
            ..Pod::default()
        },
    ];

    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("2 of 2 pods stuck".to_string())
    );
}

#[test]
fn the_last_exit_comes_from_the_restarting_container_not_one_that_merely_waits() {
    let pods = parse_pods(
        &serde_json::json!({"items": [{
            "metadata": {"name": "api-1"},
            "status": {
                "phase": "Pending",
                "initContainerStatuses": [{
                    "ready": false, "restartCount": 3, "state": {"running": {}},
                    "lastState": {"terminated": {"exitCode": 1, "reason": "Error"}}
                }],
                "containerStatuses": [{
                    "ready": false, "restartCount": 0,
                    "state": {"waiting": {"reason": "PodInitializing"}}
                }]
            }
        }]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(pods[0].stuck.as_deref(), Some("restarting"));
    assert_eq!(
        pods[0].last_exit.as_ref().map(|exit| exit.exit_code),
        Some(1)
    );
    assert_eq!(pods[0].waiting, None);
}

#[test]
fn a_replica_failure_is_a_warning_while_the_deployment_is_still_available() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();
    rollout.conditions.push(condition(
        "ReplicaFailure",
        "True",
        "FailedCreate",
        "exceeded quota",
    ));

    assert_eq!(
        health(&rollout, Some(&[])),
        Health::Warning("replicas cannot be created".to_string())
    );
}

#[test]
fn a_pod_that_cannot_be_scheduled_is_stuck_before_it_has_any_container() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.conditions[1].status = "True".to_string();
    let pods = parse_pods(
        &serde_json::json!({"items": [{
            "metadata": {"name": "api-1"},
            "status": {"phase": "Pending", "conditions": [{
                "type": "PodScheduled", "status": "False", "reason": "Unschedulable",
                "message": "0/3 nodes are available: 3 Insufficient memory."
            }]}
        }]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(pods[0].stuck.as_deref(), Some("Unschedulable"));
    let waiting = pods[0].waiting.as_ref().unwrap();
    assert_eq!(waiting.reason, "Unschedulable");
    assert_eq!(
        waiting.message,
        "0/3 nodes are available: 3 Insufficient memory."
    );
    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("1 of 1 pods Unschedulable".to_string())
    );
}

#[test]
fn a_pod_is_ready_when_its_ready_condition_says_so_whatever_its_containers_report() {
    let pods = parse_pods(
        &serde_json::json!({"items": [{
            "metadata": {"name": "api-gated"},
            "status": {
                "phase": "Running",
                "conditions": [{"type": "Ready", "status": "False", "reason": "ReadinessGatesNotReady"}],
                "containerStatuses": [{"ready": true, "restartCount": 0, "state": {"running": {}}}]
            }
        }]})
        .to_string(),
    )
    .unwrap();

    assert!(!pods[0].ready);
}

#[test]
fn a_container_that_cannot_be_created_is_stuck_and_a_terminating_pod_sorts_last() {
    let pods = parse_pods(
        &serde_json::json!({"items": [
            {"metadata": {"name": "api-leaving", "deletionTimestamp": "2026-11-09T10:00:00Z"},
             "status": {"phase": "Running", "containerStatuses": [
                {"ready": false, "restartCount": 2,
                 "state": {"waiting": {"reason": "CrashLoopBackOff"}}}]}},
            {"metadata": {"name": "api-create"},
             "status": {"phase": "Pending", "containerStatuses": [
                {"ready": false, "restartCount": 0,
                 "state": {"waiting": {"reason": "CreateContainerError"}}}]}},
            {"metadata": {"name": "api-run"},
             "status": {"phase": "Pending", "containerStatuses": [
                {"ready": false, "restartCount": 0,
                 "state": {"waiting": {"reason": "RunContainerError"}}}]}},
            {"metadata": {"name": "api-name"},
             "status": {"phase": "Pending", "containerStatuses": [
                {"ready": false, "restartCount": 0,
                 "state": {"waiting": {"reason": "InvalidImageName"}}}]}}
        ]})
        .to_string(),
    )
    .unwrap();

    assert_eq!(pods[0].name, "api-create");
    assert_eq!(pods[0].stuck.as_deref(), Some("CreateContainerError"));
    assert_eq!(pods[1].stuck.as_deref(), Some("RunContainerError"));
    assert_eq!(pods[2].stuck.as_deref(), Some("InvalidImageName"));
    assert_eq!(pods[3].name, "api-leaving");
}

#[test]
fn a_deployment_short_of_available_but_still_serving_is_a_warning_not_an_alert() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.available = 1;
    rollout.conditions[0].status = "False".to_string();
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(
        health(&rollout, Some(&pods)),
        Health::Warning("1 of 2 available".to_string())
    );
    assert_eq!(
        health(&rollout, None),
        Health::Warning("1 of 2 available".to_string())
    );
}

#[test]
fn nothing_serving_is_an_alert_even_when_the_available_condition_is_true() {
    let mut rollout = parse_deployment(DEPLOYMENT).unwrap();
    rollout.available = 0;

    assert_eq!(
        health(&rollout, Some(&[])),
        Health::Alert("0 of 2 available".to_string())
    );
}

#[test]
fn a_deployment_with_fewer_updated_replicas_than_desired_is_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-rolling-out.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((2, 4)));
}

#[test]
fn a_deployment_caught_up_with_its_spec_is_not_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-rolled-out.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_crash_loop_at_the_current_template_is_not_rolling_out() {
    let rollout = in_flight(include_str!("fixtures/deployment-crash-loop.json"));
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(rollout.rolling_out(&pods), None);
}

#[test]
fn a_crash_loop_of_another_template_does_not_hide_a_rollout() {
    let mut rollout = in_flight(include_str!("fixtures/deployment-crash-loop.json"));
    rollout.image = "ghcr.io/acme/api:3f9a1c7e5b2d4086a1c3e5f7092b4d6f8a0c2e41".to_string();
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(rollout.rolling_out(&pods), Some((3, 3)));
}

#[test]
fn a_last_pod_still_starting_is_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-slow-last-pod.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn a_recreate_with_nothing_ready_yet_is_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-recreate.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn a_scale_down_not_yet_observed_never_counts_more_updated_than_desired() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-scale-down.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((3, 3)));
}

#[test]
fn old_replicas_still_running_are_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-old-replicas.json")).unwrap();

    assert_eq!(rollout.replicas, 5);
    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn ready_replicas_not_yet_available_are_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-min-ready.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn a_paused_deployment_is_not_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-paused.json")).unwrap();

    assert!(rollout.paused);
    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_deployment_whose_progress_says_paused_is_not_rolling_out() {
    let mut rollout = parse_deployment(include_str!("fixtures/deployment-paused.json")).unwrap();
    rollout.paused = false;

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_deployment_whose_generation_is_not_yet_observed_is_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-unobserved.json")).unwrap();

    assert_eq!(rollout.generation, 8);
    assert_eq!(rollout.observed_generation, 7);
    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn a_stalled_rollout_is_not_rolling_out() {
    let rollout = parse_deployment(DEPLOYMENT).unwrap();

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_steady_deployment_with_an_unready_pod_is_not_rolling_out() {
    let rollout =
        parse_deployment(include_str!("fixtures/deployment-steady-unready.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_scale_up_is_not_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-scale-up.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_steady_crash_loop_whose_pods_were_not_read_is_not_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-crash-loop.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), None);
}

#[test]
fn a_template_without_a_sha_never_excuses_a_crash_loop_without_one() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-no-sha.json")).unwrap();
    let mut pods = parse_pods(PODS).unwrap();
    for pod in &mut pods {
        pod.sha = None;
    }

    assert_eq!(rollout.rolling_out(&pods), Some((4, 4)));
}

#[test]
fn a_rollback_to_an_existing_replica_set_is_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-rollback.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((0, 4)));
}

#[test]
fn a_recreate_with_no_pod_left_is_rolling_out() {
    let rollout =
        parse_deployment(include_str!("fixtures/deployment-recreate-mid-way.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((0, 4)));
}

#[test]
fn a_recreate_back_to_an_existing_replica_set_with_nothing_available_is_rolling_out() {
    let rollout =
        parse_deployment(include_str!("fixtures/deployment-recreate-reused.json")).unwrap();

    assert_eq!(rollout.rolling_out(&[]), Some((4, 4)));
}

#[test]
fn a_steady_crash_loop_whose_pods_were_read_is_not_rolling_out() {
    let rollout = parse_deployment(include_str!("fixtures/deployment-crash-loop.json")).unwrap();
    let pods = parse_pods(PODS).unwrap();

    assert_eq!(rollout.rolling_out(&pods), None);
}

#[test]
fn a_recreate_rollback_with_one_pod_available_is_rolling_out() {
    let rollout =
        parse_deployment(include_str!("fixtures/deployment-recreate-rollback.json")).unwrap();
    let pods = parse_pods(include_str!("fixtures/pods-recreate-rollback.json")).unwrap();

    assert_eq!(rollout.rolling_out(&pods), Some((4, 4)));
}

#[test]
fn a_scale_up_from_zero_is_not_rolling_out() {
    let rollout =
        parse_deployment(include_str!("fixtures/deployment-scale-from-zero.json")).unwrap();
    let pods = parse_pods(include_str!("fixtures/pods-scale-from-zero.json")).unwrap();

    assert_eq!(rollout.rolling_out(&pods), None);
}

fn in_flight(json: &str) -> Rollout {
    let mut rollout = parse_deployment(json).unwrap();
    for condition in &mut rollout.conditions {
        if condition.kind == "Progressing" {
            condition.reason = "ReplicaSetUpdated".to_string();
        }
    }
    rollout
}
