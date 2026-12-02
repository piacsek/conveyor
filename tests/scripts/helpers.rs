use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub fn calls(root: &Path) -> Vec<String> {
    fs::read_to_string(root.join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

pub fn link_script(root: &Path, name: &str) {
    let scripts = root.join("scripts");
    fs::create_dir_all(&scripts).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join(name);
    symlink(source, scripts.join(name)).unwrap();
}

pub fn recorder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/record-call.sh")
}

pub fn which(program: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("{program} is not on PATH"))
}

pub fn repository(root: &Path) -> PathBuf {
    let work = root.join("work");
    fs::create_dir_all(root.join("home")).unwrap();
    fs::create_dir_all(work.join("src")).unwrap();
    fs::create_dir_all(work.join("tests")).unwrap();
    git(&work, &["init", "-q", "-b", "main"]);
    git(&work, &["config", "user.name", "Test"]);
    git(&work, &["config", "user.email", "test@example.com"]);
    fs::write(work.join(".gitignore"), "/target\n").unwrap();
    fs::write(work.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(work.join("CHANGELOG.md"), "## v0.1.0\n").unwrap();
    fs::write(work.join("README.md"), "readme\n").unwrap();
    fs::write(work.join("AGENTS.md"), "agents\n").unwrap();
    link_script(&work, "dev-install-skippable.sh");
    link_script(&work, "feeds-binary.sh");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-qm", "initial"]);
    git(&work, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&work, &["checkout", "-qb", "topic"]);
    work
}

pub fn released(root: &Path, tag: &str) -> PathBuf {
    let work = repository(root);
    link_script(&work, "fragments.sh");
    link_script(&work, "next-version.sh");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-qm", "release scripts"]);
    git(&work, &["tag", tag]);
    work
}

pub fn fragment(work: &Path, name: &str, text: &str) {
    committed(work, &format!("changes/{name}.md"), text);
}

pub fn committed(work: &Path, path: &str, text: &str) {
    let file = work.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
    git(work, &["add", "-A"]);
    git(work, &["commit", "-qm", path]);
}

pub fn git(dir: &Path, args: &[&str]) {
    let status = isolated(Command::new("git").current_dir(dir).args(args))
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

pub fn isolated(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
}

pub fn another_build(root: &Path) -> PathBuf {
    build_in(&root.join("elsewhere"))
}

pub fn build_in(worktree: &Path) -> PathBuf {
    let binary = worktree.join("target/release/conveyor");
    fs::create_dir_all(binary.parent().unwrap()).unwrap();
    symlink(which("true"), &binary).unwrap();
    binary
}

pub fn link_conveyor_dev(root: &Path, target: &Path) {
    let bin = root.join("home/.local/bin");
    fs::create_dir_all(&bin).unwrap();
    symlink(target, bin.join("conveyor-dev")).unwrap();
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn piped(script: &str, input: &str) -> Output {
    piped_on(&std::env::var_os("PATH").unwrap(), script, input)
}

pub fn piped_on(search_path: &std::ffi::OsStr, script: &str, input: &str) -> Output {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join(script);
    let mut child = Command::new(which("bash"))
        .arg(path)
        .env("PATH", search_path)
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

pub fn without_jq(root: &Path) -> PathBuf {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    for dir in std::env::split_paths(&path) {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name != "jq" && fs::symlink_metadata(bin.join(&name)).is_err() {
                std::os::unix::fs::symlink(entry.path(), bin.join(&name)).unwrap();
            }
        }
    }
    bin
}

pub fn sandbox_bin(root: &Path) -> PathBuf {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for program in [
        "bash", "dirname", "git", "grep", "ln", "ps", "readlink", "rm", "sed", "sleep",
    ] {
        symlink(which(program), bin.join(program)).unwrap();
    }
    symlink(recorder(), bin.join("cargo")).unwrap();
    symlink(recorder(), bin.join("cargo-nextest")).unwrap();
    bin
}

pub fn recording_pager(root: &Path, paged: &Path) -> PathBuf {
    let pager = root.join("pager.sh");
    fs::write(
        &pager,
        format!(
            "#!/bin/sh\necho \"$0\" >> '{}'\ncat >/dev/null\n",
            paged.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&pager, fs::Permissions::from_mode(0o755)).unwrap();
    pager
}

pub fn on_a_terminal(command: &Command) -> Output {
    let mut words = vec![command.get_program().to_os_string()];
    words.extend(command.get_args().map(|arg| arg.to_os_string()));
    let mut script = Command::new("script");
    if cfg!(target_os = "macos") {
        script.arg("-q").arg("/dev/null").args(&words);
    } else {
        let line: Vec<String> = words
            .iter()
            .map(|word| format!("'{}'", word.to_string_lossy().replace('\'', "'\\''")))
            .collect();
        script.args(["-qec", &line.join(" "), "/dev/null"]);
    }
    if let Some(dir) = command.get_current_dir() {
        script.current_dir(dir);
    }
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => script.env(key, value),
            None => script.env_remove(key),
        };
    }
    script.env("GIT_CONFIG_GLOBAL", "/dev/null");
    script.env("GIT_CONFIG_NOSYSTEM", "1");
    script.env_remove("GIT_DIR");
    script.env_remove("GIT_WORK_TREE");
    script.env_remove("GIT_INDEX_FILE");
    script.stdin(std::process::Stdio::null()).output().unwrap()
}
