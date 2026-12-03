use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::{Server, deploy_config, dispatching_shim, kubectl_shim, wait_for_file_line};

#[test]
#[ignore]
fn s_then_k_hands_the_terminal_to_k9s_and_takes_it_back_when_k9s_quits() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    let dir = home.path().display();
    k9s_shim(
        home.path(),
        &format!(
            "echo \"$*\" > '{dir}/k9s.args'\necho 'K9S IS RUNNING'\nsleep 1\nread line\necho \"$line\" > '{dir}/k9s.read'"
        ),
    );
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

#[test]
#[ignore]
fn a_k9s_killed_in_raw_mode_leaves_the_shell_cooked_after_conveyor_quits() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(home.path(), "stty raw -echo\nkill -9 $$");
    let config = deploy_config(home.path());
    let stty = home.path().join("stty.txt");
    let server = Server::sized("k9s-raw", "26");
    server.respawn_with_args(
        &[
            ("HOME", &home.path().display().to_string()),
            ("PATH", &path),
            ("CONVEYOR_CONFIG", &config),
        ],
        "/bin/sh",
        &[
            "-c",
            &format!("\"$0\"; stty -a > {}", stty.display()),
            env!("CARGO_BIN_EXE_conveyor"),
        ],
    );
    server.wait_for_screen("Deployed api (2)");

    server.send_keys(&["l", "l", "l", "S", "k"]);
    server.wait_for_screen("k9s stopped by a signal: press any key to go back");
    server.send_keys(&["x"]);
    server.wait_for_screen("Deployed api (2)");
    server.send_keys(&["q"]);
    let modes = wait_for_file_line(&stty, "icanon");
    let words: Vec<&str> = modes.split_whitespace().collect();

    assert!(words.contains(&"icanon"), "{modes}");
    assert!(words.contains(&"echo"), "{modes}");
}

#[test]
#[ignore]
fn a_failing_k9s_leaves_its_reason_on_screen_until_a_key_is_pressed() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(
        home.path(),
        "echo 'Error: unknown flag: --bogus' >&2\nexit 3",
    );
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-failing", "26");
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
    let held = server.wait_for_screen("k9s exited with 3: press any key to go back");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let still_held = server.wait_for_screen("k9s exited with 3: press any key to go back");
    server.send_keys(&["x"]);
    let back = server.wait_for_screen("k9s exited with 3 (see its log: k9s info)");

    assert!(held.contains("Error: unknown flag: --bogus"), "{held}");
    assert!(
        still_held.contains("Error: unknown flag: --bogus"),
        "{still_held}"
    );
    assert!(!back.contains("press any key"), "{back}");
}

#[test]
#[ignore]
fn ctrl_c_while_k9s_starts_stops_k9s_and_leaves_conveyor_running() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(home.path(), "echo 'K9S IS STARTING'\nsleep 5");
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-ctrl-c", "26");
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
    server.wait_for_screen("K9S IS STARTING");
    server.send_keys(&["C-c"]);
    server.wait_for_screen("k9s stopped by a signal: press any key to go back");
    server.send_keys(&["x"]);
    let screen = server.wait_for_screen("Deployed api (2)");

    assert!(screen.contains("k9s stopped by a signal"), "{screen}");
    assert!(!screen.contains("press any key"), "{screen}");
}

#[test]
#[ignore]
fn a_key_left_over_when_k9s_quits_does_not_reach_conveyor() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(home.path(), "echo 'K9S IS RUNNING'\nread line");
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-left-over", "26");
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
    let sent = server
        .tmux(&["send-keys", "x", "Enter", "q"])
        .status()
        .unwrap();
    server.wait_for_screen("Deployed api (2)");
    std::thread::sleep(std::time::Duration::from_millis(500));
    server.send_keys(&["?"]);

    assert!(sent.success());
    server.wait_for_screen("focus column");
}

#[test]
#[ignore]
fn ctrl_c_while_the_shell_mode_is_put_back_leaves_conveyor_running() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    k9s_shim(home.path(), "exit 0");
    let restoring = home.path().join("stty.restoring");
    let stty = home.path().join("bin").join("stty");
    fs::write(
        &stty,
        format!(
            "#!/bin/sh\n/bin/stty \"$@\"\n[ \"$1\" = -g ] && exit 0\necho restoring > '{}'\nsleep 3\n",
            restoring.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&stty, fs::Permissions::from_mode(0o755)).unwrap();
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-stty-ctrl-c", "26");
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
    wait_for_file_line(&restoring, "restoring");
    server.send_keys(&["C-c"]);
    let screen = server.wait_for_screen("stty exited with");

    assert!(screen.contains("Deployed api (2)"), "{screen}");
}

#[test]
#[ignore]
fn a_loading_screen_stays_on_the_alternate_screen_while_k9s_starts() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    let started = home.path().join("k9s.started");
    k9s_shim(
        home.path(),
        &format!("echo started > '{}'\nsleep 3", started.display()),
    );
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-splash", "26");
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
    wait_for_file_line(&started, "started");
    let screen = server.wait_for_screen("Opening k9s on staging");
    let alternate = server
        .tmux(&["display-message", "-p", "#{alternate_on} #{cursor_flag}"])
        .output()
        .unwrap();

    assert!(screen.contains("ctx-staging / api"), "{screen}");
    assert!(!screen.contains("Deployed api (2)"), "{screen}");
    assert_eq!(String::from_utf8_lossy(&alternate.stdout), "1 0\n");
    server.wait_for_screen("Deployed api (2)");
}

#[test]
#[ignore]
fn the_shell_prompt_comes_back_where_conveyor_started_after_k9s_moved_the_saved_cursor() {
    let home = tempfile::tempdir().unwrap();
    let path = dispatching_shim(home.path());
    kubectl_shim(home.path());
    let started = home.path().join("k9s.started");
    k9s_shim(
        home.path(),
        &format!(
            "echo started > '{}'\nsleep 1\nprintf '\\033[?1049h\\033[?1049l\\033[26;150H'",
            started.display()
        ),
    );
    let config = deploy_config(home.path());
    let server = Server::sized("k9s-saved-cursor", "26");
    server.respawn_with_args(
        &[
            ("HOME", &home.path().display().to_string()),
            ("PATH", &path),
            ("CONVEYOR_CONFIG", &config),
        ],
        "/bin/sh",
        &[
            "-c",
            "printf \"one\\ntwo\\nthree\\n\"; \"$0\"; echo AFTER; exec sleep 30",
            env!("CARGO_BIN_EXE_conveyor"),
        ],
    );
    server.wait_for_screen("Deployed api (2)");

    server.send_keys(&["l", "l", "l", "S", "k"]);
    let screen = quit_once_back(&server, &started);
    let lines: Vec<&str> = screen.lines().collect();

    assert_eq!(lines.get(3), Some(&"AFTER"), "{screen}");
}

fn k9s_shim(home: &Path, script: &str) {
    let k9s = home.join("bin").join("k9s");
    fs::write(&k9s, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&k9s, fs::Permissions::from_mode(0o755)).unwrap();
}

fn quit_once_back(server: &Server, started: &Path) -> String {
    wait_for_file_line(started, "started");
    server.wait_for_screen("Opening k9s on staging");
    server.wait_for_screen("Deployed api (2)");
    server.send_keys(&["q"]);
    server.wait_for_screen("AFTER")
}
