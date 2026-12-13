use std::path::Path;
use std::process::Command;

use crate::helpers::{stderr, stdout};

#[test]
fn the_ratknife_example_prints_the_pinned_version() {
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args([
            "run",
            "--quiet",
            "--locked",
            "--example",
            "ratknife",
            "--",
            "--version",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "ratknife 0.0.2\n");
}
