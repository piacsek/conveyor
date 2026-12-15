use std::io;
use std::sync::atomic::Ordering;

use conveyor::config::{Deploy, DeployEnv};
use conveyor::model::deployed::Deployed;
use conveyor::sources::fetch::DeploySource;

use crate::fakes::{FakeGithub, FakeKube, SHA, deployment_json};

const KUBECONFIG: &str = include_str!("../fixtures/kubeconfig.json");

#[test]
fn a_timed_out_row_on_a_tsh_context_says_how_to_log_in_again() {
    let kube = kube(vec![("uat", timed_out())], Ok(KUBECONFIG));

    let deployed = fetch(&kube, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
    assert_eq!(
        deployed.rows[0].error.as_ref().unwrap().message(),
        "kubectl did not answer within 15s"
    );
}

#[test]
fn a_tsh_context_carries_the_tsh_its_kubeconfig_runs_with_its_proxy_and_teleport_cluster() {
    let kube = kube(
        vec![("uat", timed_out()), ("split", timed_out())],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[
            ("uat", "teleport.acme.example-uat"),
            ("split", "teleport.acme.example-split"),
        ],
    );

    let uat = deployed.rows[0].teleport.clone().unwrap();
    let split = deployed.rows[1].teleport.clone().unwrap();
    assert_eq!(uat.tsh, "/usr/local/bin/tsh");
    assert_eq!(uat.proxy.as_deref(), Some("teleport.acme.example:443"));
    assert_eq!(uat.cluster.as_deref(), Some("teleport.acme.example"));
    assert_eq!(split.tsh, "tsh");
    assert_eq!(split.proxy, None);
    assert_eq!(split.cluster.as_deref(), Some("teleport.acme.example"));
}

#[test]
fn a_tsh_context_carries_the_env_and_insecure_flag_of_its_exec() {
    let kube = kube(
        vec![("home", timed_out()), ("uat", timed_out())],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[
            ("home", "teleport.acme.example-home"),
            ("uat", "teleport.acme.example-uat"),
        ],
    );

    let home = deployed.rows[0].teleport.clone().unwrap();
    let uat = deployed.rows[1].teleport.clone().unwrap();
    assert_eq!(home.env.len(), 1);
    assert_eq!(home.env[0].0, "TELEPORT_HOME");
    assert_eq!(home.env[0].1, "/home/me/.tsh-acme");
    assert!(home.insecure);
    assert!(uat.env.is_empty());
    assert!(!uat.insecure);
}

#[test]
fn a_timed_out_row_with_no_context_takes_the_current_context_of_the_kubeconfig() {
    let kube = kube(vec![("uat", timed_out())], Ok(KUBECONFIG));

    let deployed = fetch(&kube, &[("uat", "")]);

    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
}

#[test]
fn the_two_argument_kube_cluster_form_names_the_cluster_too() {
    let kube = kube(vec![("split", timed_out())], Ok(KUBECONFIG));

    let deployed = fetch(&kube, &[("split", "teleport.acme.example-split")]);

    assert_eq!(
        deployed.rows[0].kube_cluster(),
        Some("acme-blue-green-cluster-07")
    );
}

#[test]
fn the_kubeconfig_is_read_once_for_every_timed_out_row_of_a_fetch() {
    let kube = kube(
        vec![("uat", timed_out()), ("qa", timed_out())],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[
            ("uat", "teleport.acme.example-uat"),
            ("qa", "teleport.acme.example-uat"),
        ],
    );

    assert_eq!(kube.kubeconfig_reads.load(Ordering::SeqCst), 1);
    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
    assert_eq!(deployed.rows[1].kube_cluster(), Some("uat"));
}

#[test]
fn a_timed_out_row_on_another_exec_reads_as_today() {
    let kube = kube(
        vec![
            ("prod", timed_out()),
            ("login", timed_out()),
            ("nocluster", timed_out()),
        ],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[
            ("prod", "acme-prod"),
            ("login", "teleport.acme.example-login"),
            ("nocluster", "teleport.acme.example-nocluster"),
        ],
    );

    assert_eq!(deployed.rows[0].kube_cluster(), None);
    assert_eq!(deployed.rows[1].kube_cluster(), None);
    assert_eq!(deployed.rows[2].kube_cluster(), None);
}

#[test]
fn a_timed_out_row_without_an_exec_reads_as_today() {
    let kube = kube(
        vec![
            ("token", timed_out()),
            ("nouser", timed_out()),
            ("missing", timed_out()),
        ],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[
            ("token", "acme-token"),
            ("nouser", "acme-nouser"),
            ("missing", "acme-nowhere"),
        ],
    );

    assert_eq!(deployed.rows[0].kube_cluster(), None);
    assert_eq!(deployed.rows[1].kube_cluster(), None);
    assert_eq!(deployed.rows[2].kube_cluster(), None);
}

#[test]
fn a_timed_out_row_with_an_unreadable_kubeconfig_reads_as_today() {
    let failing = kube(
        vec![("uat", timed_out())],
        Err("error: open config: permission denied"),
    );
    let garbled = kube(vec![("uat", timed_out())], Ok("not json"));

    let failed = fetch(&failing, &[("uat", "teleport.acme.example-uat")]);
    let unparsed = fetch(&garbled, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(failed.rows[0].kube_cluster(), None);
    assert_eq!(
        failed.rows[0].error.as_ref().unwrap().message(),
        "kubectl did not answer within 15s"
    );
    assert_eq!(unparsed.rows[0].kube_cluster(), None);
}

#[test]
fn an_expired_tsh_session_on_a_tsh_context_says_how_to_log_in_again() {
    let kube = kube(
        vec![(
            "uat",
            Err(io::Error::other("ERROR: Active profile expired.")),
        )],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(&kube, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
    assert_eq!(
        deployed.rows[0].error.as_ref().unwrap().message(),
        "ERROR: Active profile expired."
    );
}

#[test]
fn a_failed_tsh_exec_plugin_on_a_tsh_context_says_how_to_log_in_again() {
    let kube = kube(
        vec![(
            "uat",
            Err(io::Error::other(
                "Unable to connect to the server: getting credentials: exec: executable tsh failed with exit code 1",
            )),
        )],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(&kube, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
}

#[test]
fn another_failure_on_a_tsh_context_still_carries_its_cluster() {
    let kube = kube(
        vec![(
            "uat",
            Err(io::Error::other(
                "Error from server (NotFound): deployments.apps \"api\" not found",
            )),
        )],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(&kube, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
    assert!(!deployed.rows[0].logged_out());
}

#[test]
fn a_row_read_fine_on_a_tsh_context_carries_its_cluster_from_one_kubeconfig_read() {
    let kube = kube(
        vec![
            (
                "uat",
                Ok(deployment_json(&format!("ghcr.io/acme/api:{SHA}"))),
            ),
            (
                "qa",
                Ok(deployment_json(&format!("ghcr.io/acme/api:{SHA}"))),
            ),
        ],
        Ok(KUBECONFIG),
    );

    let deployed = fetch(
        &kube,
        &[("uat", "teleport.acme.example-uat"), ("qa", "acme-prod")],
    );

    assert_eq!(kube.kubeconfig_reads.load(Ordering::SeqCst), 1);
    assert_eq!(deployed.rows[0].kube_cluster(), Some("uat"));
    assert!(!deployed.rows[0].logged_out());
    assert_eq!(deployed.rows[1].kube_cluster(), None);
}

#[test]
fn an_unreadable_kubeconfig_leaves_a_row_read_fine_as_it_was() {
    let kube = kube(
        vec![(
            "uat",
            Ok(deployment_json(&format!("ghcr.io/acme/api:{SHA}"))),
        )],
        Err("error: open config: permission denied"),
    );

    let deployed = fetch(&kube, &[("uat", "teleport.acme.example-uat")]);

    assert_eq!(deployed.rows[0].kube_cluster(), None);
    assert!(deployed.rows[0].error.is_none());
    assert_eq!(deployed.rows[0].sha.as_deref(), Some(SHA));
}

#[test]
fn a_fetch_waits_while_the_deployed_reads_are_held_and_reads_once_released() {
    let kube = kube(
        vec![(
            "uat",
            Ok(deployment_json(&format!("ghcr.io/acme/api:{SHA}"))),
        )],
        Ok(KUBECONFIG),
    );
    let held = conveyor::sources::kube::hold();

    std::thread::scope(|scope| {
        let reading = scope.spawn(|| fetch(&kube, &[("uat", "teleport.acme.example-uat")]));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(kube.kubeconfig_reads.load(Ordering::SeqCst), 0);
        drop(held);
        let deployed = reading.join().unwrap();
        assert_eq!(deployed.rows[0].sha.as_deref(), Some(SHA));
    });
}

fn timed_out() -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "kubectl did not answer within 15s",
    ))
}

fn kube(deployments: Vec<(&str, io::Result<String>)>, kubeconfig: Result<&str, &str>) -> FakeKube {
    let mut kube = FakeKube::with(
        deployments
            .into_iter()
            .map(|(name, answer)| (name.to_string(), answer))
            .collect(),
    );
    kube.kubeconfig = kubeconfig.map(str::to_string).map_err(str::to_string);
    kube
}

fn fetch(kube: &FakeKube, envs: &[(&str, &str)]) -> Deployed {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    let deploy = Deploy {
        env: envs
            .iter()
            .map(|(name, context)| DeployEnv {
                name: name.to_string(),
                context: context.to_string(),
                ..DeployEnv::default()
            })
            .collect(),
        ..Deploy::default()
    };
    DeploySource::new("acme/webapp".to_string(), deploy).fetch(
        &gh,
        kube,
        std::time::SystemTime::UNIX_EPOCH,
    )
}
