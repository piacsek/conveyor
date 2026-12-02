use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::{Server, deploy_config, dispatching_shim, kubectl_shim};

#[test]
#[ignore]
fn s_then_k_hands_the_terminal_to_k9s_and_takes_it_back_when_k9s_quits() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(home.path());
    let config = deploy_config(home.path());
    let server = Server::sized("k9s", "26");
    server.respawn(
        &[
            ("HOME", &home.path().display().to_string()),
            ("PATH", &path),
            ("CONVEYOR_CONFIG", &config),
        ],
        env!("CARGO_BIN_EXE_conveyor"),
    );
    server.wait_for_screen("Deployed api (2)");

    server.send_keys(&["l", "l", "l", "S", "k"]);
    server.wait_for_screen("K9S IS RUNNING");
    server.send_keys(&["q", "Enter"]);
    let screen = server.wait_for_screen("Deployed api (2)");

    assert!(!screen.contains("K9S IS RUNNING"), "{screen}");
    assert_eq!(
        fs::read_to_string(home.path().join("k9s.args")).unwrap(),
        "--context ctx-staging --namespace api --command pods\n"
    );
    assert_eq!(
        fs::read_to_string(home.path().join("k9s.read")).unwrap(),
        "q\n"
    );
    server.send_keys(&["?"]);
    server.wait_for_screen("focus column");
}

fn k9s_shim(home: &Path) {
    let k9s = home.join("bin").join("k9s");
    let dir = home.display();
    fs::write(
        &k9s,
        format!(
            "#!/bin/sh\necho \"$*\" > '{dir}/k9s.args'\necho 'K9S IS RUNNING'\nsleep 1\nread line\necho \"$line\" > '{dir}/k9s.read'\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&k9s, fs::Permissions::from_mode(0o755)).unwrap();
}
