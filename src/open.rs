use std::io;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::PoisonError;

use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, enable_raw_mode};

use crate::app::K9sTarget;
use crate::events::TERMINAL;

pub trait Opener {
    fn open(&self, url: &str) -> io::Result<()>;
    fn copy(&self, text: &str) -> io::Result<()>;
    fn k9s(&self, target: &K9sTarget) -> io::Result<()>;
}

pub struct SystemOpener {
    open_program: PathBuf,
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
        Self { open_program }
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

pub fn k9s_command(target: &K9sTarget) -> Command {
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

pub fn run_k9s(command: &mut Command) -> io::Result<()> {
    let status = command.status().map_err(|err| not_found("k9s", err))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) => Err(io::Error::other(format!("k9s exited with {code}"))),
        None => Err(io::Error::other("k9s stopped by a signal")),
    }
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

    fn k9s(&self, target: &K9sTarget) -> io::Result<()> {
        let _held = TERMINAL.lock().unwrap_or_else(PoisonError::into_inner);
        ratatui::try_restore()?;
        let ran = run_k9s(&mut k9s_command(target));
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        ran
    }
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

    fn k9s(&self, _: &K9sTarget) -> io::Result<()> {
        Err(io::Error::other("demo: k9s is not run"))
    }
}
