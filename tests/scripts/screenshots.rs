use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::helpers::stderr;

#[test]
#[ignore = "renders through freeze, Google Chrome and the FiraCode Nerd Font"]
fn only_the_named_image_is_rendered_and_twice_in_a_row_with_the_same_bytes_whatever_the_zone() {
    if let Some(missing) = missing_tool() {
        eprintln!("skipping: {missing}");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first");
    let second = dir.path().join("second");

    let first_run = screenshots(&["--only", "queue-health"], &first, "Pacific/Kiritimati");
    let second_run = screenshots(&["--only", "queue-health"], &second, "Pacific/Pago_Pago");

    assert!(first_run.status.success(), "{}", stderr(&first_run));
    assert!(second_run.status.success(), "{}", stderr(&second_run));
    assert_eq!(images(&first), vec!["queue-health.png"]);
    assert!(
        fs::read(first.join("queue-health.png")).unwrap()
            == fs::read(second.join("queue-health.png")).unwrap(),
        "queue-health.png differs between two runs"
    );
}

#[test]
#[ignore = "renders through freeze, Google Chrome and the FiraCode Nerd Font"]
fn an_image_name_the_script_does_not_draw_is_refused() {
    if let Some(missing) = missing_tool() {
        eprintln!("skipping: {missing}");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");

    let output = screenshots(&["--only", "detials"], &out, "UTC");

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).ends_with("screenshots: no image named detials\n"),
        "{}",
        stderr(&output)
    );
}

fn screenshots(args: &[&str], out: &Path, zone: &str) -> Output {
    Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/screenshots.sh"))
        .args(args)
        .arg(out)
        .env("TZ", zone)
        .output()
        .unwrap()
}

fn images(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn missing_tool() -> Option<&'static str> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if !on_path("freeze") {
        return Some("freeze is not installed (brew install charmbracelet/tap/freeze)");
    }
    if !Path::new("/Applications/Google Chrome.app").exists()
        && !on_path("google-chrome")
        && !on_path("chromium")
    {
        return Some("Google Chrome is not installed");
    }
    if !home
        .join("Library/Fonts/FiraCodeNerdFont-Regular.ttf")
        .is_file()
        && !Path::new("/usr/share/fonts/truetype/firacode/FiraCodeNerdFont-Regular.ttf").is_file()
    {
        return Some("the FiraCode Nerd Font is not installed");
    }
    None
}

fn on_path(program: &str) -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .any(|dir| dir.join(program).is_file())
}
