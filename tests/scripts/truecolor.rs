use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::helpers::{stderr, stdout, which};

#[test]
fn reversed_text_swaps_its_foreground_and_background() {
    let output = truecolor("\x1b[31;44;7mX");

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "\x1b[0;38;2;137;180;250m\x1b[48;2;243;139;168mX"
    );
}

#[test]
fn reversed_text_without_a_background_draws_on_the_default_foreground() {
    let output = truecolor("\x1b[1m\x1b[7mX");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with("\x1b[0;1;38;2;30;30;46m\x1b[48;2;205;214;244mX"),
        "{:?}",
        stdout(&output)
    );
}

#[test]
fn struck_text_stays_struck() {
    let output = truecolor("\x1b[9mX");

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "\x1b[0;9;38;2;205;214;244mX");
}

#[test]
fn a_reset_ends_both_reverse_and_strike() {
    let output = truecolor("\x1b[7;9mX\x1b[0mY");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with("\x1b[0;38;2;205;214;244mY"),
        "{:?}",
        stdout(&output)
    );
}

#[test]
fn their_own_codes_end_reverse_and_strike() {
    let output = truecolor("\x1b[7;9mX\x1b[27;29mY");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with("\x1b[0;38;2;205;214;244mY"),
        "{:?}",
        stdout(&output)
    );
}

fn truecolor(input: &str) -> Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/truecolor.py");
    let mut child = Command::new(which("python3"))
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
