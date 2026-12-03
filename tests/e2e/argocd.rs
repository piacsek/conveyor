use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::{Server, dispatching_shim, wait_for_file_line};

#[test]
#[ignore]
fn s_then_u_then_y_runs_argocd_app_sync_on_the_environment_and_says_it_started() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_behind_main(home.path());
    let log = home.path().join("argocd.log");
    tool(
        home.path(),
        "argocd",
        &format!("echo \"$*\" >> '{}'", log.display()),
    );
    let config = home.path().join("conveyor.toml");
    fs::write(
        &config,
        "[[repo]]\nname = \"acme/webapp\"\n\n[[repo.deploy]]\nsystem = \"api\"\n\n[[repo.deploy.env]]\nname = \"uat\"\ncontext = \"ctx-uat\"\nnamespace = \"api\"\ndeployment = \"api\"\nargocd_app = \"acme-uat\"\n",
    )
    .unwrap();
    let server = Server::sized("argocd", "26");
    server.respawn(
        &[
            ("HOME", &home.path().display().to_string()),
            ("PATH", &path),
            ("CONVEYOR_CONFIG", &config.display().to_string()),
        ],
        env!("CARGO_BIN_EXE_conveyor"),
    );
    server.wait_for_screen("↓1");

    server.send_keys(&["l", "l", "l", "S", "u"]);
    server.wait_for_screen("sync acme-uat (uat, ↓1 behind main)?");
    server.send_keys(&["y"]);
    let screen = server.wait_for_screen("sync of acme-uat started");

    assert!(screen.contains("Deployed api (1)"), "{screen}");
    assert_eq!(
        wait_for_file_line(&log, "app sync"),
        "app sync acme-uat --async\n"
    );
}

fn kubectl_behind_main(home: &Path) {
    let deployment = home.join("deployment.json");
    fs::write(
        &deployment,
        r#"{"spec":{"replicas":1,"selector":{"matchLabels":{"app":"api"}},"template":{"spec":{"containers":[{"image":"ghcr.io/acme/api:71861969e06a72c124f1852adc1db4c5408a795d"}]}}},"status":{"replicas":1,"updatedReplicas":1,"readyReplicas":1,"availableReplicas":1,"conditions":[{"type":"Available","status":"True"}]}}"#,
    )
    .unwrap();
    let pods = home.join("pods.json");
    fs::write(&pods, include_str!("../fixtures/pods.json")).unwrap();
    tool(
        home,
        "kubectl",
        &format!(
            "case \"$*\" in *'get pods -l app=api'*) cat '{}';; *) cat '{}';; esac",
            pods.display(),
            deployment.display()
        ),
    );
}

fn tool(home: &Path, name: &str, script: &str) {
    let program = home.join("bin").join(name);
    fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}
