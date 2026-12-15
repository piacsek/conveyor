use std::fs::File;
use std::io;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::buffer::Buffer;
use ratatui::crossterm::cursor::{MoveTo, Show, position};
use ratatui::crossterm::event::Event;
use ratatui::crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode, size,
};
use ratatui::crossterm::{execute, queue};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use crate::app::{Handoff, K9sTarget};
use crate::events;
use crate::events::{Crossterm, EventSource};
use crate::sources::kube::{CliKubectl, KubeContext};
use crate::sources::spawning;
use crate::ui::splash::Splash;

pub trait Opener {
    fn open(&self, url: &str) -> io::Result<()>;
    fn copy(&self, text: &str) -> io::Result<()>;
    fn hand_over(&self, handoff: &Handoff) -> Handover;
}

pub struct Handover {
    pub left: bool,
    pub result: io::Result<()>,
}

pub struct SystemOpener {
    open_program: PathBuf,
    kube: CliKubectl,
}

impl Default for SystemOpener {
    fn default() -> Self {
        Self::with_open_program(Self::default_open_program().into())
    }
}

/// Accept a URL for the browser only when it is a web URL. Check URLs come from whatever
/// GitHub App or CI posted the check, not from GitHub itself, and `open`/`xdg-open` would
/// otherwise launch `file://` paths, app bundles or any custom URL scheme handler.
pub fn web_url(url: &str) -> io::Result<&str> {
    let scheme_ok = |scheme: &str| {
        url.get(..scheme.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
            && url.len() > scheme.len()
    };
    if scheme_ok("https://") || scheme_ok("http://") {
        Ok(url)
    } else {
        Err(io::Error::other(format!(
            "refusing to open `{url}`: not an http(s) URL"
        )))
    }
}

impl SystemOpener {
    /// The browser launcher to spawn instead of the platform's `open`/`xdg-open`; tests
    /// point it at a program that does not exist so nothing is ever launched.
    pub fn with_open_program(open_program: PathBuf) -> Self {
        Self {
            open_program,
            kube: CliKubectl::default(),
        }
    }

    pub fn with_kube(self, kube: CliKubectl) -> Self {
        Self { kube, ..self }
    }

    fn default_open_program() -> &'static str {
        if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        }
    }

    pub fn copy_args() -> Vec<String> {
        if cfg!(target_os = "macos") {
            vec!["pbcopy".to_string()]
        } else {
            ["xclip", "-selection", "clipboard"]
                .map(str::to_string)
                .to_vec()
        }
    }
}

fn check(name: &str, status: std::process::ExitStatus) -> io::Result<()> {
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{name} exited with {status}")))
    }
}

fn not_found(name: &str, err: io::Error) -> io::Error {
    if err.kind() == io::ErrorKind::NotFound {
        io::Error::new(io::ErrorKind::NotFound, format!("{name} not found on PATH"))
    } else {
        err
    }
}

pub fn handoff_command(handoff: &Handoff) -> Command {
    match handoff {
        Handoff::K9s(target) => k9s_command(target),
        Handoff::TshLogin(target) => {
            let teleport = &target.teleport;
            let mut command = Command::new(&teleport.tsh);
            command.args(["kube", "login", &teleport.kube_cluster]);
            for (flag, value) in [
                ("--proxy", &teleport.proxy),
                ("--cluster", &teleport.cluster),
            ] {
                if let Some(value) = value {
                    command.arg(format!("{flag}={value}"));
                }
            }
            if teleport.insecure {
                command.arg("--insecure");
            }
            command.envs(teleport.env.iter().map(|(name, value)| (name, value)));
            command
        }
    }
}

fn k9s_command(target: &K9sTarget) -> Command {
    let mut command = Command::new("k9s");
    for (flag, value) in [
        ("--context", &target.context),
        ("--namespace", &target.namespace),
    ] {
        if !value.is_empty() {
            command.args([flag, value]);
        }
    }
    command.args(["--command", "pods"]);
    command
}

fn terminal() -> Option<File> {
    File::open("/dev/tty").ok()
}

fn terminal_mode() -> io::Result<Option<String>> {
    let Some(tty) = terminal() else {
        return Ok(None);
    };
    let output = {
        let _alone = spawning();
        Command::new("stty")
            .arg("-g")
            .stdin(tty)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?
    }
    .wait_with_output()?;
    check("stty", output.status)?;
    Ok(Some(
        String::from_utf8_lossy(&output.stdout).trim().to_string(),
    ))
}

fn set_terminal_mode(mode: &str) -> io::Result<()> {
    let Some(tty) = terminal() else {
        return Ok(());
    };
    let mut child = {
        let _alone = spawning();
        Command::new("stty")
            .arg(mode)
            .stdin(tty)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?
    };
    check("stty", child.wait()?)
}

static INTERRUPTS_KILL: OnceLock<Arc<AtomicBool>> = OnceLock::new();

struct InterruptsIgnored(&'static AtomicBool);

fn ignore_interrupts() -> InterruptsIgnored {
    let kill = INTERRUPTS_KILL.get_or_init(|| {
        let kill = Arc::new(AtomicBool::new(true));
        for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGQUIT] {
            let _ = signal_hook::flag::register_conditional_default(signal, kill.clone());
        }
        kill
    });
    kill.store(false, Ordering::SeqCst);
    InterruptsIgnored(kill)
}

impl Drop for InterruptsIgnored {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

pub fn draw_splash(out: impl Write, area: Rect, target: &K9sTarget) -> io::Result<()> {
    let mut buffer = Buffer::empty(area);
    Splash(target).render(area, &mut buffer);
    let mut backend = CrosstermBackend::new(out);
    backend.clear()?;
    backend.draw(Buffer::empty(area).diff(&buffer).into_iter())?;
    Backend::flush(&mut backend)
}

pub fn make_way_for_k9s(
    out: &mut impl Write,
    shell_cursor: Option<(u16, u16)>,
    target: &K9sTarget,
    size: impl FnOnce() -> io::Result<(u16, u16)>,
) -> io::Result<()> {
    if shell_cursor.is_none() {
        return execute!(out, LeaveAlternateScreen);
    }
    let (width, height) = size()?;
    draw_splash(out, Rect::new(0, 0, width, height), target)
}

pub fn make_way_for_tsh(out: &mut impl Write) -> io::Result<()> {
    execute!(out, LeaveAlternateScreen, Show)
}

pub fn peek_at_the_shell(
    out: &mut impl Write,
    query: impl FnOnce() -> io::Result<(u16, u16)>,
) -> io::Result<Option<(u16, u16)>> {
    execute!(out, LeaveAlternateScreen)?;
    let cursor = query().ok();
    execute!(out, EnterAlternateScreen)?;
    Ok(cursor)
}

pub fn take_back(out: &mut impl Write, shell_cursor: Option<(u16, u16)>) -> io::Result<()> {
    if let Some((column, row)) = shell_cursor {
        queue!(out, MoveTo(column, row))?;
    }
    queue!(out, EnterAlternateScreen)?;
    out.flush()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Exited(i32),
    Stopped,
}

impl Exit {
    fn reason(&self, handoff: &Handoff) -> Option<String> {
        let program = handoff.program();
        match self {
            Self::Quit => None,
            Self::Exited(code) => Some(format!("{program} exited with {code}")),
            Self::Stopped => Some(format!("{program} stopped by a signal")),
        }
    }

    pub fn result(&self, handoff: &Handoff) -> io::Result<()> {
        match (self, self.reason(handoff), handoff) {
            (Self::Exited(_), Some(reason), Handoff::K9s(_)) => Err(io::Error::other(format!(
                "{reason} (see its log: k9s info)"
            ))),
            (_, Some(reason), _) => Err(io::Error::other(reason)),
            (_, None, _) => Ok(()),
        }
    }
}

pub fn run_program(program: &str, command: &mut Command) -> io::Result<Exit> {
    let mut child = {
        let _alone = spawning();
        command.spawn().map_err(|err| not_found(program, err))?
    };
    Ok(match child.wait()?.code() {
        Some(0) => Exit::Quit,
        Some(code) => Exit::Exited(code),
        None => Exit::Stopped,
    })
}

pub fn hold_after(
    out: &mut impl Write,
    keys: &mut impl EventSource,
    handoff: &Handoff,
    exit: &Exit,
) -> io::Result<()> {
    let result = exit.result(handoff);
    let (Exit::Exited(_), Some(reason), Err(failed)) = (exit, exit.reason(handoff), &result) else {
        return result;
    };
    wait_for_a_key(out, keys, &reason)
        .map_err(|held| io::Error::other(format!("{failed}; {held}")))
        .and(result)
}

fn wait_for_a_key(
    out: &mut impl Write,
    keys: &mut impl EventSource,
    reason: &str,
) -> io::Result<()> {
    while keys.poll(Duration::ZERO)? {
        keys.read()?;
    }
    write!(out, "\r\n{reason}: press any key to go back")?;
    out.flush()?;
    loop {
        if let Event::Key(key) = keys.read()?
            && key.is_press()
        {
            break;
        }
    }
    write!(out, "\r")?;
    execute!(out, Clear(ClearType::CurrentLine))
}

impl Opener for SystemOpener {
    fn open(&self, url: &str) -> io::Result<()> {
        let name = self.open_program.display().to_string();
        let status = Command::new(&self.open_program)
            .arg(web_url(url)?)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|err| not_found(&name, err))?;
        check(&name, status)
    }

    fn copy(&self, text: &str) -> io::Result<()> {
        let args = Self::copy_args();
        let mut child = Command::new(&args[0])
            .args(&args[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| not_found(&args[0], err))?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin.write_all(text.as_bytes())?;
        }
        check(&args[0], child.wait()?)
    }

    fn hand_over(&self, handoff: &Handoff) -> Handover {
        match handoff {
            Handoff::K9s(_) => take_the_terminal(handoff),
            Handoff::TshLogin(_) => keeping_context(&self.kube, || take_the_terminal(handoff)),
        }
    }
}

fn take_the_terminal(handoff: &Handoff) -> Handover {
    let suspended = events::suspend();
    let ignored = ignore_interrupts();
    let (peeked, splash) = make_way(handoff);
    let shell_cursor = peeked.as_ref().ok().copied().flatten();
    let left = disable_raw_mode();
    let (cooked, ran) = match &left {
        Ok(()) => (
            terminal_mode(),
            run_program(handoff.program(), &mut handoff_command(handoff)),
        ),
        Err(_) => (Ok(None), Ok(Exit::Quit)),
    };
    let restored = cooked.and_then(|mode| mode.map_or(Ok(()), |mode| set_terminal_mode(&mode)));
    let raw = enable_raw_mode();
    let ran = ran.and_then(|exit| match raw {
        Ok(()) => hold_after(&mut io::stdout(), &mut Crossterm, handoff, &exit),
        Err(_) => exit.result(handoff),
    });
    let screen = take_back(&mut io::stdout(), shell_cursor);
    drop(ignored);
    drop(suspended);
    Handover {
        left: true,
        result: peeked
            .and(splash)
            .and(left)
            .and(ran)
            .and(restored)
            .and(raw)
            .and(screen),
    }
}

fn make_way(handoff: &Handoff) -> (io::Result<Option<(u16, u16)>>, io::Result<()>) {
    match handoff {
        Handoff::K9s(target) => {
            let peeked = peek_at_the_shell(&mut io::stdout(), position);
            let shell_cursor = peeked.as_ref().ok().copied().flatten();
            let splash = make_way_for_k9s(&mut io::stdout(), shell_cursor, target, size);
            (peeked, splash)
        }
        Handoff::TshLogin(_) => (Ok(None), make_way_for_tsh(&mut io::stdout())),
    }
}

pub fn keeping_context(kube: &impl KubeContext, hand_over: impl FnOnce() -> Handover) -> Handover {
    let before = kube.current_context().ok();
    let mut handover = hand_over();
    let Some(before) = before else {
        return handover;
    };
    if kube.current_context().ok().as_deref() == Some(before.as_str()) {
        return handover;
    }
    if let Err(err) = kube.use_context(&before) {
        let back = format!("could not switch kubectl back to {before}: {err}");
        handover.result = Err(io::Error::other(match handover.result {
            Ok(()) => back,
            Err(failed) => format!("{failed}; {back}"),
        }));
    }
    handover
}

#[derive(Default)]
pub struct DemoOpener {
    system: SystemOpener,
}

impl Opener for DemoOpener {
    fn open(&self, _url: &str) -> io::Result<()> {
        Err(io::Error::other(
            "demo: acme/* is made up, so nothing was opened",
        ))
    }

    fn copy(&self, text: &str) -> io::Result<()> {
        self.system.copy(text)
    }

    fn hand_over(&self, handoff: &Handoff) -> Handover {
        Handover {
            left: false,
            result: Err(io::Error::other(format!(
                "demo: {} is not run",
                handoff.program()
            ))),
        }
    }
}
