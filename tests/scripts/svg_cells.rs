use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use crate::helpers::{stderr, which};

const WINDOW: &str =
    r##"<rect width="135.00" height="134.00" fill="#1e1e2e" x="0.00px" y="0.00px"/>"##;

#[test]
fn a_background_cell_moves_onto_the_advance_of_the_font() {
    let dir = tempfile::tempdir().unwrap();
    let svg = drawing(
        dir.path(),
        r##"<rect fill="#cdd6f4" x="36.67px" y="23.04px" height="17.80px" width="20.83333px"/>"##,
    );

    let output = svg_cells(&svg, "0.61538");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&svg).unwrap().contains(
            r##"<rect fill="#cdd6f4" x="37.23px" y="23.04px" height="17.80px" width="17.23px"/>"##
        ),
        "{}",
        fs::read_to_string(&svg).unwrap()
    );
}

#[test]
fn the_window_background_stays_where_freeze_put_it() {
    let dir = tempfile::tempdir().unwrap();
    let svg = drawing(
        dir.path(),
        r##"<rect fill="#cdd6f4" x="36.67px" y="23.04px" height="17.80px" width="20.83333px"/>"##,
    );

    let output = svg_cells(&svg, "0.61538");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&svg).unwrap().contains(WINDOW),
        "{}",
        fs::read_to_string(&svg).unwrap()
    );
}

fn drawing(dir: &Path, cell: &str) -> std::path::PathBuf {
    let svg = dir.join("shot.svg");
    fs::write(
        &svg,
        format!(
            r#"<svg width="135.00" height="134.00">{WINDOW}{cell}<g font-family="FiraCode Nerd Font" font-size="14.00px"><text x="20.00px" y="36.80px" xml:space="preserve"><tspan>abcd</tspan></text></g></svg>"#
        ),
    )
    .unwrap();
    svg
}

fn svg_cells(svg: &Path, advance: &str) -> Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/svg-cells.py");
    Command::new(which("python3"))
        .arg(script)
        .arg(svg)
        .arg(advance)
        .output()
        .unwrap()
}
