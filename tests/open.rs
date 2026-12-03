use std::io;
use std::process::Command;
use std::time::{Duration, Instant};

use conveyor::app::K9sTarget;
use conveyor::open::{
    Opener, SystemOpener, draw_splash, k9s_command, peek_at_the_shell, run_k9s, take_back, web_url,
};
use ratatui::layout::Rect;

#[test]
fn copy_uses_the_platform_tool() {
    let copy = SystemOpener::copy_args();
    if cfg!(target_os = "macos") {
        assert_eq!(copy, vec!["pbcopy"]);
    } else {
        assert_eq!(copy, vec!["xclip", "-selection", "clipboard"]);
    }
}

#[test]
fn only_web_urls_reach_the_platform_opener() {
    for url in ["https://ci/test", "HTTPS://ci/test", "http://ci/test"] {
        assert_eq!(web_url(url).expect(url), url);
    }
    for url in [
        "file:///etc/passwd",
        "/Applications/Calculator.app",
        "-a Calculator",
        "vscode://file/etc/passwd",
        "https://",
        "",
        "ĥttps://x",
    ] {
        let err = web_url(url).expect_err(url).to_string();
        assert!(err.contains("not an http(s) URL"), "{url}: {err}");
        // A program that does not exist: a regression would surface as `not found on PATH`,
        // never as a launched app.
        let opener = SystemOpener::with_open_program("/nonexistent/conveyor-test-open".into());
        let err = opener
            .open(url)
            .expect_err("the system opener refuses before it spawns")
            .to_string();
        assert!(err.starts_with("refusing to open"), "{url}: {err}");
    }
}

#[test]
fn the_system_opener_spawns_the_injected_program_for_a_web_url() {
    let opener = SystemOpener::with_open_program("/nonexistent/conveyor-test-open".into());
    let err = opener.open("https://ci/test").unwrap_err().to_string();
    assert!(err.contains("not found on PATH"), "{err}");
}

#[test]
fn the_demo_never_runs_k9s() {
    let target = target("ctx-prod", "web");

    let handover = conveyor::open::DemoOpener::default().k9s(&target);

    assert!(!handover.left);
    assert_eq!(
        handover.result.unwrap_err().to_string(),
        "demo: k9s is not run"
    );
}

#[test]
fn k9s_opens_on_the_pods_of_the_context_and_namespace() {
    let command = k9s_command(&target("ctx-prod", "web"));

    let args: Vec<_> = command.get_args().collect();
    assert_eq!(command.get_program(), "k9s");
    assert_eq!(args.len(), 6);
    assert_eq!(args[0], "--context");
    assert_eq!(args[1], "ctx-prod");
    assert_eq!(args[2], "--namespace");
    assert_eq!(args[3], "web");
    assert_eq!(args[4], "--command");
    assert_eq!(args[5], "pods");
}

#[test]
fn an_empty_context_or_namespace_leaves_its_flag_to_the_kubeconfig() {
    let command = k9s_command(&target("", ""));

    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--command");
    assert_eq!(args[1], "pods");
}

#[test]
fn a_k9s_that_is_not_installed_says_so() {
    let err = run_k9s(&mut Command::new("/nonexistent/conveyor-test-k9s"))
        .unwrap_err()
        .to_string();

    assert_eq!(err, "k9s not found on PATH");
}

#[test]
fn a_k9s_that_exits_non_zero_names_its_code() {
    let mut command = Command::new("sh");
    command.args(["-c", "exit 3"]);

    let err = run_k9s(&mut command).unwrap_err().to_string();

    assert_eq!(err, "k9s exited with 3 (see its log: k9s info)");
}

#[test]
fn a_k9s_that_fails_names_the_first_line_it_wrote_to_stderr() {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "printf '\\n  \\n\\033[31mError: unknown flag: --bogus\\033[0m\\007\\nUsage: k9s\\n' >&2; exit 3",
    ]);

    let err = run_k9s(&mut command).unwrap_err().to_string();

    assert_eq!(err, "k9s exited with 3: Error: unknown flag: --bogus");
}

#[test]
fn a_k9s_reason_is_read_only_from_the_first_few_kib() {
    let mut command = Command::new("sh");
    command.args(["-c", "head -c 20000 /dev/zero | tr '\\0' x >&2; exit 3"]);

    let err = run_k9s(&mut command).unwrap_err().to_string();

    assert!(
        err.len() <= "k9s exited with 3: ".len() + 4096,
        "{}",
        err.len()
    );
}

#[test]
fn a_process_k9s_leaves_behind_holding_stderr_does_not_hold_up_the_footer() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 5 >/dev/null & echo boom >&2; exit 3"]);
    let started = Instant::now();

    let err = run_k9s(&mut command).unwrap_err().to_string();

    assert_eq!(err, "k9s exited with 3: boom");
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_k9s_killed_by_a_signal_says_so() {
    let mut command = Command::new("sh");
    command.args(["-c", "kill -9 $$"]);

    let err = run_k9s(&mut command).unwrap_err().to_string();

    assert_eq!(err, "k9s stopped by a signal");
}

#[test]
fn a_k9s_that_quits_cleanly_says_nothing() {
    let mut command = Command::new("sh");
    command.args(["-c", "exit 0"]);

    assert!(run_k9s(&mut command).is_ok());
}

#[test]
fn taking_the_terminal_back_puts_the_shell_cursor_back_before_the_alternate_screen() {
    let mut out = Vec::new();

    take_back(&mut out, Some((4, 7))).unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "\x1b[8;5H\x1b[?1049h");
}

#[test]
fn taking_the_terminal_back_without_a_known_shell_cursor_only_enters_the_alternate_screen() {
    let mut out = Vec::new();

    take_back(&mut out, None).unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "\x1b[?1049h");
}

#[test]
fn the_splash_never_writes_the_cell_a_wide_character_covers() {
    let mut out = Vec::new();
    let wide = K9sTarget {
        env: "修复修复".to_string(),
        ..target("acme-staging", "acme-web")
    };

    draw_splash(&mut out, Rect::new(0, 0, 18, 4), &wide).unwrap();

    let sent = String::from_utf8(out).unwrap();
    let after = sent.split_once('修').unwrap().1;
    assert!(after.starts_with('\x1b'), "{sent:?}");
}

#[test]
fn the_shell_cursor_is_read_on_the_shell_screen_and_the_alternate_screen_entered_again() {
    let mut out = Vec::new();

    let cursor = peek_at_the_shell(&mut out, || Ok((2, 9))).unwrap();

    assert_eq!(cursor, Some((2, 9)));
    assert_eq!(String::from_utf8(out).unwrap(), "\x1b[?1049l\x1b[?1049h");
}

#[test]
fn a_shell_cursor_the_terminal_does_not_answer_is_left_unknown() {
    let mut out = Vec::new();

    let cursor = peek_at_the_shell(&mut out, || Err(io::Error::other("timed out"))).unwrap();

    assert_eq!(cursor, None);
    assert_eq!(String::from_utf8(out).unwrap(), "\x1b[?1049l\x1b[?1049h");
}

fn target(context: &str, namespace: &str) -> K9sTarget {
    K9sTarget {
        context: context.to_string(),
        namespace: namespace.to_string(),
        ..Default::default()
    }
}
