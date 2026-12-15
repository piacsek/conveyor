use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::io::Write;
use std::process::Command;
use std::time::Duration;

use conveyor::app::{Handoff, K9sTarget, TshTarget};
use conveyor::events::EventSource;
use conveyor::model::kubeconfig::Teleport;
use conveyor::open::{
    Exit, Handover, Opener, SystemOpener, draw_splash, handoff_command, hold_after,
    keeping_context, make_way_for_k9s, make_way_for_tsh, peek_at_the_shell, run_program, take_back,
    web_url,
};
use conveyor::sources::failure::Failure;
use conveyor::sources::kube::KubeContext;
use ratatui::crossterm::cursor::MoveTo;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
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

    let handover = conveyor::open::DemoOpener::default().hand_over(&Handoff::K9s(target));

    assert!(!handover.left);
    assert_eq!(
        handover.result.unwrap_err().to_string(),
        "demo: k9s is not run"
    );
}

#[test]
fn k9s_opens_on_the_pods_of_the_context_and_namespace() {
    let command = handoff_command(&k9s("ctx-prod", "web"));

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
    let command = handoff_command(&k9s("", ""));

    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--command");
    assert_eq!(args[1], "pods");
}

#[test]
fn a_k9s_that_is_not_installed_says_so() {
    let err = run_program("k9s", &mut Command::new("/nonexistent/conveyor-test-k9s"))
        .unwrap_err()
        .to_string();

    assert_eq!(err, "k9s not found on PATH");
}

#[test]
fn a_k9s_that_exits_non_zero_names_its_code() {
    let mut command = Command::new("sh");
    command.args(["-c", "exit 3"]);

    let exit = run_program("k9s", &mut command).unwrap();

    assert_eq!(exit, Exit::Exited(3));
    assert_eq!(
        exit.result(&k9s("", "")).unwrap_err().to_string(),
        "k9s exited with 3 (see its log: k9s info)"
    );
}

#[test]
fn a_k9s_killed_by_a_signal_says_so() {
    let mut command = Command::new("sh");
    command.args(["-c", "kill -9 $$"]);

    let exit = run_program("k9s", &mut command).unwrap();

    assert_eq!(exit, Exit::Stopped);
    assert_eq!(
        exit.result(&k9s("", "")).unwrap_err().to_string(),
        "k9s stopped by a signal"
    );
}

#[test]
fn a_k9s_that_quits_cleanly_says_nothing() {
    let mut command = Command::new("sh");
    command.args(["-c", "exit 0"]);

    let exit = run_program("k9s", &mut command).unwrap();

    assert_eq!(exit, Exit::Quit);
    assert!(exit.result(&k9s("", "")).is_ok());
}

#[test]
fn a_failing_k9s_holds_its_output_until_a_key_typed_after_the_prompt() {
    let mut keys = Keys::new(
        vec![press('a')],
        vec![Event::Resize(80, 24), release('b'), press('x'), press('y')],
    );
    let mut out = Vec::new();

    let held = hold_after(&mut out, &mut keys, &k9s("", ""), &Exit::Exited(3));

    assert_eq!(
        held.unwrap_err().to_string(),
        "k9s exited with 3 (see its log: k9s info)"
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "\r\nk9s exited with 3: press any key to go back\r\x1b[2K"
    );
    assert_eq!(keys.after.len(), 1);
    assert_eq!(keys.after[0], press('y'));
}

#[test]
fn a_k9s_stopped_by_a_signal_is_not_held() {
    let mut keys = Keys::new(vec![], vec![press('x')]);
    let mut out = Vec::new();

    let held = hold_after(&mut out, &mut keys, &k9s("", ""), &Exit::Stopped);

    assert_eq!(held.unwrap_err().to_string(), "k9s stopped by a signal");
    assert!(out.is_empty());
    assert_eq!(keys.after.len(), 1);
}

#[test]
fn a_k9s_that_quits_cleanly_is_not_held() {
    let mut keys = Keys::new(vec![], vec![press('x')]);
    let mut out = Vec::new();

    let held = hold_after(&mut out, &mut keys, &k9s("", ""), &Exit::Quit);

    assert!(held.is_ok());
    assert!(out.is_empty());
    assert_eq!(keys.after.len(), 1);
}

#[test]
fn a_terminal_that_stops_answering_ends_the_hold_and_says_so_after_the_exit() {
    let mut keys = Keys::new(vec![], vec![]);
    let mut out = Vec::new();

    let held = hold_after(&mut out, &mut keys, &k9s("", ""), &Exit::Exited(1));

    assert_eq!(
        held.unwrap_err().to_string(),
        "k9s exited with 1 (see its log: k9s info); no terminal"
    );
}

#[test]
fn tsh_logs_in_to_the_kube_cluster_of_the_environment() {
    let command = handoff_command(&tsh("acme-uat"));

    let args: Vec<_> = command.get_args().collect();
    assert_eq!(command.get_program(), "tsh");
    assert_eq!(args.len(), 3);
    assert_eq!(args[0], "kube");
    assert_eq!(args[1], "login");
    assert_eq!(args[2], "acme-uat");
}

#[test]
fn tsh_runs_as_the_kubeconfig_names_it_with_its_proxy_and_teleport_cluster() {
    let handoff = Handoff::TshLogin(TshTarget {
        env: "uat".to_string(),
        teleport: Teleport {
            kube_cluster: "acme-uat".to_string(),
            tsh: "/opt/teleport/bin/tsh".to_string(),
            proxy: Some("teleport.acme.example:443".to_string()),
            cluster: Some("acme-leaf".to_string()),
            ..Default::default()
        },
    });

    let command = handoff_command(&handoff);

    let args: Vec<_> = command.get_args().collect();
    assert_eq!(command.get_program(), "/opt/teleport/bin/tsh");
    assert_eq!(args.len(), 5);
    assert_eq!(args[0], "kube");
    assert_eq!(args[1], "login");
    assert_eq!(args[2], "acme-uat");
    assert_eq!(args[3], "--proxy=teleport.acme.example:443");
    assert_eq!(args[4], "--cluster=acme-leaf");
}

#[test]
fn tsh_runs_with_the_env_and_insecure_flag_of_the_kubeconfigs_exec() {
    let handoff = Handoff::TshLogin(TshTarget {
        env: "uat".to_string(),
        teleport: Teleport {
            kube_cluster: "acme-uat".to_string(),
            tsh: "tsh".to_string(),
            env: vec![(
                "TELEPORT_HOME".to_string(),
                "/home/me/.tsh-acme".to_string(),
            )],
            insecure: true,
            ..Default::default()
        },
    });

    let command = handoff_command(&handoff);

    let args: Vec<_> = command.get_args().collect();
    let envs: Vec<_> = command.get_envs().collect();
    assert_eq!(args.len(), 4);
    assert_eq!(args[3], "--insecure");
    assert_eq!(envs.len(), 1);
    assert_eq!(envs[0].0, "TELEPORT_HOME");
    assert_eq!(envs[0].1, Some(std::ffi::OsStr::new("/home/me/.tsh-acme")));
}

#[test]
fn the_demo_never_runs_tsh() {
    let handover = conveyor::open::DemoOpener::default().hand_over(&tsh("acme-uat"));

    assert!(!handover.left);
    assert_eq!(
        handover.result.unwrap_err().to_string(),
        "demo: tsh is not run"
    );
}

#[test]
fn a_tsh_that_is_not_installed_says_so() {
    let err = run_program(
        tsh("acme-uat").program(),
        &mut Command::new("/nonexistent/conveyor-test-tsh"),
    )
    .unwrap_err()
    .to_string();

    assert_eq!(err, "tsh not found on PATH");
}

#[test]
fn a_failing_tsh_holds_its_output_and_names_its_code() {
    let mut keys = Keys::new(vec![], vec![press('x')]);
    let mut out = Vec::new();

    let held = hold_after(&mut out, &mut keys, &tsh("acme-uat"), &Exit::Exited(1));

    assert_eq!(held.unwrap_err().to_string(), "tsh exited with 1");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "\r\ntsh exited with 1: press any key to go back\r\x1b[2K"
    );
}

#[test]
fn tsh_gets_the_shell_screen_with_the_cursor_shown() {
    let mut out = Vec::new();

    make_way_for_tsh(&mut out).unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "\x1b[?1049l\x1b[?25h");
}

#[test]
fn a_login_that_switched_kubectls_context_switches_it_back() {
    let kube = Contexts::switching("acme-staging", "teleport.acme.example-uat", Ok(()));

    let handover = keeping_context(&kube, left_with(Ok(())));

    assert!(handover.result.is_ok());
    assert_eq!(kube.restored.borrow().len(), 1);
    assert_eq!(kube.restored.borrow()[0], "acme-staging");
}

#[test]
fn a_login_that_kept_kubectls_context_switches_nothing() {
    let kube = Contexts::switching("acme-staging", "acme-staging", Ok(()));

    let handover = keeping_context(&kube, left_with(Ok(())));

    assert!(handover.result.is_ok());
    assert!(kube.restored.borrow().is_empty());
}

#[test]
fn a_context_that_could_not_be_switched_back_says_so() {
    let kube = Contexts::switching(
        "acme-staging",
        "teleport.acme.example-uat",
        Err("error: no context exists with the name: \"acme-staging\""),
    );

    let handover = keeping_context(&kube, left_with(Ok(())));

    assert_eq!(
        handover.result.unwrap_err().to_string(),
        "could not switch kubectl back to acme-staging: error: no context exists with the name: \"acme-staging\""
    );
}

#[test]
fn a_failed_login_and_a_failed_switch_back_both_show() {
    let kube = Contexts::switching(
        "acme-staging",
        "teleport.acme.example-uat",
        Err("permission denied"),
    );

    let handover = keeping_context(&kube, left_with(Err("tsh exited with 1")));

    assert_eq!(
        handover.result.unwrap_err().to_string(),
        "tsh exited with 1; could not switch kubectl back to acme-staging: permission denied"
    );
}

#[test]
fn a_context_that_could_not_be_read_first_is_left_as_tsh_leaves_it() {
    let kube = Contexts {
        before: None,
        ..Contexts::switching("", "teleport.acme.example-uat", Ok(()))
    };

    let handover = keeping_context(&kube, left_with(Ok(())));

    assert!(handover.result.is_ok());
    assert!(kube.restored.borrow().is_empty());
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
fn an_unanswered_cursor_query_still_brings_the_prompt_back_to_the_shell_cursor() {
    let mut terminal = OneSlotTerminal::at((3, 12));
    execute!(terminal, EnterAlternateScreen, MoveTo(40, 20)).unwrap();

    let shell_cursor =
        peek_at_the_shell(&mut terminal, || Err(io::Error::other("no answer"))).unwrap();
    make_way_for_k9s(
        &mut terminal,
        shell_cursor,
        &target("acme-staging", "acme-web"),
        || Ok((80, 24)),
    )
    .unwrap();
    execute!(
        terminal,
        EnterAlternateScreen,
        MoveTo(70, 22),
        LeaveAlternateScreen
    )
    .unwrap();
    take_back(&mut terminal, shell_cursor).unwrap();
    execute!(terminal, LeaveAlternateScreen).unwrap();

    assert_eq!(terminal.cursor, (3, 12));
}

#[test]
fn a_known_shell_cursor_keeps_the_splash_up_until_k9s_draws() {
    let mut out = Vec::new();
    let staging = K9sTarget {
        env: "acme-staging".to_string(),
        ..target("acme-staging", "acme-web")
    };

    make_way_for_k9s(&mut out, Some((3, 12)), &staging, || Ok((80, 24))).unwrap();

    let written = String::from_utf8(out).unwrap();
    assert!(written.contains("Opening"));
    assert!(!written.contains("\x1b[?1049l"));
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

fn k9s(context: &str, namespace: &str) -> Handoff {
    Handoff::K9s(target(context, namespace))
}

fn tsh(cluster: &str) -> Handoff {
    Handoff::TshLogin(TshTarget {
        env: "uat".to_string(),
        teleport: Teleport {
            kube_cluster: cluster.to_string(),
            tsh: "tsh".to_string(),
            ..Default::default()
        },
    })
}

fn target(context: &str, namespace: &str) -> K9sTarget {
    K9sTarget {
        context: context.to_string(),
        namespace: namespace.to_string(),
        ..Default::default()
    }
}

struct Contexts {
    before: Option<&'static str>,
    after: &'static str,
    reads: RefCell<usize>,
    restore: Result<(), &'static str>,
    restored: RefCell<Vec<String>>,
}

impl Contexts {
    fn switching(
        before: &'static str,
        after: &'static str,
        restore: Result<(), &'static str>,
    ) -> Self {
        Self {
            before: Some(before),
            after,
            reads: RefCell::new(0),
            restore,
            restored: RefCell::new(Vec::new()),
        }
    }
}

impl KubeContext for Contexts {
    fn current_context(&self) -> Result<String, Failure> {
        let read = *self.reads.borrow();
        *self.reads.borrow_mut() += 1;
        match (read, self.before) {
            (0, Some(before)) => Ok(before.to_string()),
            (0, None) => Err("error: current-context is not set".to_string().into()),
            _ => Ok(self.after.to_string()),
        }
    }

    fn use_context(&self, name: &str) -> Result<(), Failure> {
        self.restored.borrow_mut().push(name.to_string());
        self.restore.map_err(|err| err.to_string().into())
    }
}

fn left_with(result: Result<(), &'static str>) -> impl FnOnce() -> Handover {
    move || Handover {
        left: true,
        result: result.map_err(io::Error::other),
    }
}

struct Keys {
    before: VecDeque<Event>,
    after: VecDeque<Event>,
}

impl Keys {
    fn new(before: Vec<Event>, after: Vec<Event>) -> Self {
        Self {
            before: before.into(),
            after: after.into(),
        }
    }
}

impl EventSource for Keys {
    fn poll(&mut self, timeout: Duration) -> io::Result<bool> {
        assert_eq!(timeout, Duration::ZERO);
        Ok(!self.before.is_empty())
    }

    fn read(&mut self) -> io::Result<Event> {
        self.before
            .pop_front()
            .or_else(|| self.after.pop_front())
            .ok_or_else(|| io::Error::other("no terminal"))
    }
}

fn press(c: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
}

fn release(c: char) -> Event {
    Event::Key(KeyEvent::new_with_kind(
        KeyCode::Char(c),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ))
}

struct OneSlotTerminal {
    cursor: (u16, u16),
    saved: (u16, u16),
    pending: Vec<u8>,
}

impl OneSlotTerminal {
    fn at(cursor: (u16, u16)) -> Self {
        Self {
            cursor,
            saved: (0, 0),
            pending: Vec::new(),
        }
    }

    fn apply(&mut self, params: &str, last: char) {
        match (params, last) {
            ("?1049", 'h') => self.saved = self.cursor,
            ("?1049", 'l') => self.cursor = self.saved,
            (_, 'H') => {
                let mut numbers = params.split(';').map(|n| n.parse::<u16>().unwrap_or(1));
                let row = numbers.next().unwrap_or(1);
                let column = numbers.next().unwrap_or(1);
                self.cursor = (column - 1, row - 1);
            }
            _ => {}
        }
    }
}

impl Write for OneSlotTerminal {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let text = String::from_utf8(std::mem::take(&mut self.pending)).unwrap();
        for sequence in text.split("\x1b[").skip(1) {
            let end = sequence.find(|c: char| ('@'..='~').contains(&c)).unwrap();
            self.apply(&sequence[..end], sequence[end..].chars().next().unwrap());
        }
        Ok(())
    }
}
