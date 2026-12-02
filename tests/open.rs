use conveyor::open::{Opener, SystemOpener, web_url};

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
    let target = conveyor::app::K9sTarget {
        context: "ctx-prod".to_string(),
        namespace: "web".to_string(),
    };

    let err = conveyor::open::DemoOpener::default()
        .k9s(&target)
        .unwrap_err()
        .to_string();

    assert_eq!(err, "demo: k9s is not run");
}
