use std::fs;

use super::Server;

#[test]
#[ignore]
fn the_demo_draws_my_prs_with_no_gh_and_no_config() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-prs", "30");

    demo(&server, home.path());

    let screen = server.wait_for_screen("🔁 Retry webhook");
    assert!(screen.contains("#4830 Add rate limit"), "{screen}");
}

#[test]
#[ignore]
fn the_demo_fills_all_four_columns_with_no_gh_no_kubectl_and_no_config() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-columns", "40");

    demo(&server, home.path());

    server.wait_for_screen("🔁 Retry webhook");
    server.wait_for_screen("erin · position 1");
    server.wait_for_screen("bob · run 312");
    server.wait_for_screen("CrashLoopBackOff");
    server.wait_for_screen("#4766 Retry failed webhooks");
    server.wait_for_screen("logged out? tsh kube login uat");
}

#[test]
#[ignore]
fn the_demo_says_so_in_the_footer() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-marker", "30");

    demo(&server, home.path());

    let screen = server.wait_for_screen("🔁 Retry webhook");
    assert!(screen.contains("demo \u{25aa}"), "{screen}");
}

#[test]
#[ignore]
fn the_demo_says_so_under_the_help_pane() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-help", "30");
    demo(&server, home.path());
    server.wait_for_screen("🔁 Retry webhook");

    server.send_keys(&["?"]);

    let screen = server.wait_for_screen("any key returns");
    assert!(screen.contains("demo"), "{screen}");
}

#[test]
#[ignore]
fn rerunning_the_failed_checks_of_a_demo_pull_request_changes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-rerun", "30");
    demo(&server, home.path());
    server.wait_for_screen("🔁 Retry webhook");
    server.send_keys(&["j"]);

    server.send_keys(&["S"]);
    server.wait_for_screen("Manage webapp#4821");
    server.send_keys(&["f"]);

    server.wait_for_screen("demo: nothing was changed");
}

#[test]
#[ignore]
fn opening_a_pull_request_in_the_demo_opens_nothing() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-open", "30");
    demo(&server, home.path());
    server.wait_for_screen("🔁 Retry webhook");

    server.send_keys(&["p"]);

    server.wait_for_screen("demo: acme/* is made up, so nothing was opened");
}

#[test]
#[ignore]
fn the_demo_draws_from_the_clock_conveyor_demo_now_names() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-clock", "34");
    let empty = home.path().join("empty-bin");
    fs::create_dir_all(&empty).unwrap();
    server.respawn_with_args(
        &[
            ("HOME", &home.path().display().to_string()),
            ("PATH", &empty.display().to_string()),
            ("TZ", "UTC"),
            ("CONVEYOR_DEMO_NOW", "2026-11-18T14:23:00Z"),
        ],
        env!("CARGO_BIN_EXE_conveyor"),
        &["--demo"],
    );
    server.wait_for_screen("🔁 Retry webhook");

    server.send_keys(&["l", "H"]);

    server.wait_for_screen("read at 14:23:00");
}

#[test]
#[ignore]
fn a_demo_page_of_two_counts_all_five_and_loads_the_rest_as_the_end_is_reached() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config").join("conveyor");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "[prs]\nlimit = 2\n").unwrap();
    let server = Server::sized("demo-pages", "40");
    demo(&server, home.path());
    let screen = server.wait_for_screen("PRs (5)");
    assert!(!screen.contains("Pin the ingress chart"), "{screen}");

    server.send_keys(&["G"]);
    server.wait_for_screen("Pin the ingress chart");
    server.send_keys(&["G"]);
    server.wait_for_screen("Spike: parallel");

    server.send_keys(&["r"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let screen = server.wait_for_screen("Spike: parallel");
    assert!(screen.contains("Pin the ingress chart"), "{screen}");
    assert!(screen.contains("PRs (5)"), "{screen}");
}

#[test]
#[ignore]
fn the_demo_details_pane_shows_each_staging_pods_cpu_and_memory() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-usage", "40");

    demo(&server, home.path());
    server.wait_for_screen("🔁 Retry webhook");
    server.wait_for_screen("CrashLoopBackOff");
    server.send_keys(&["l", "l", "l", "j", "d"]);

    let screen = server.wait_for_screen("CPU 78%  Mem 88%");
    assert!(screen.contains("CPU 12%  Mem 41%"), "{screen}");
}

#[test]
#[ignore]
fn the_demo_warns_on_the_cards_of_its_hot_environments() {
    let home = tempfile::tempdir().unwrap();
    let server = Server::sized("demo-hot", "40");

    demo(&server, home.path());
    let screen = server.wait_for_screen("Mem 88%");
    assert!(screen.contains("CPU 97%"), "{screen}");
}

fn demo(server: &Server, home: &std::path::Path) {
    let empty = home.join("empty-bin");
    fs::create_dir_all(&empty).unwrap();
    server.respawn_with_args(
        &[
            ("HOME", &home.display().to_string()),
            ("PATH", &empty.display().to_string()),
        ],
        env!("CARGO_BIN_EXE_conveyor"),
        &["--demo"],
    );
}
