use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use conveyor::model::health::{EventKind, Pull};
use conveyor::model::prs::parse_timestamp;
use conveyor::sources::health_cache::{HealthCache, Month, root};

use crate::support::health_event;

#[test]
fn the_cache_lives_under_xdg_cache_home_else_under_home() {
    let home = Path::new("/home/me");

    assert_eq!(
        root(Some(PathBuf::from("/cache")), home),
        Some(PathBuf::from("/cache/conveyor/health"))
    );
    assert_eq!(
        root(None, home),
        Some(PathBuf::from("/home/me/.cache/conveyor/health"))
    );
}

#[test]
fn a_relative_or_empty_base_never_puts_the_cache_under_the_working_directory() {
    let home = Path::new("/home/me");

    assert_eq!(
        root(Some(PathBuf::from("")), home),
        Some(PathBuf::from("/home/me/.cache/conveyor/health"))
    );
    assert_eq!(
        root(Some(PathBuf::from("rel")), home),
        Some(PathBuf::from("/home/me/.cache/conveyor/health"))
    );
    assert_eq!(root(None, Path::new("")), None);
    assert_eq!(root(None, Path::new("rel")), None);
}

#[test]
fn a_month_keeps_only_the_pull_requests_with_an_event_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let pulls = vec![
        pull(7, &[(EventKind::Kicked, "2027-02-01T00:00:00Z")]),
        pull(8, &[(EventKind::Merged, "2027-03-01T00:00:00Z")]),
    ];

    cache.store("acme/webapp", february(), &pulls);

    let loaded = cache.load("acme/webapp", february()).unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].number, 7);
    assert_eq!(loaded[0].url, "https://github.com/acme/webapp/pull/7");
}

#[test]
fn every_kind_of_event_survives_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let kinds = [
        EventKind::Queued,
        EventKind::Kicked,
        EventKind::Removed,
        EventKind::LeftMerged,
        EventKind::Merged,
        EventKind::Pushed,
        EventKind::Committed,
    ];
    let stamps = [
        "2027-02-01T00:00:01Z",
        "2027-02-01T00:00:02Z",
        "2027-02-01T00:00:03Z",
        "2027-02-01T00:00:04Z",
        "2027-02-01T00:00:05Z",
        "2027-02-01T00:00:06Z",
        "2027-02-01T00:00:07Z",
    ];
    let events: Vec<(EventKind, &str)> = kinds.into_iter().zip(stamps).collect();

    cache.store("acme/webapp", february(), &[pull(7, &events)]);

    let loaded = cache.load("acme/webapp", february()).unwrap();
    assert_eq!(loaded[0], pull(7, &events));
}

#[test]
fn a_month_keeps_the_base_of_each_pull_request_and_reads_it_as_closed() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let mut queued = pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")]);
    queued.base = "release".to_string();
    queued.open = true;

    cache.store("acme/webapp", february(), &[queued]);

    let loaded = cache.load("acme/webapp", february()).unwrap();
    assert_eq!(loaded[0].base, "release");
    assert!(!loaded[0].open);
}

#[test]
fn a_month_keeps_every_event_of_a_pull_request_with_one_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let events = [
        (EventKind::Queued, "2027-01-31T23:00:00Z"),
        (EventKind::Queued, "2027-02-27T23:00:00Z"),
        (EventKind::LeftMerged, "2027-03-01T01:00:00Z"),
        (EventKind::Merged, "2027-03-01T01:00:01Z"),
    ];

    cache.store("acme/webapp", february(), &[pull(7, &events)]);

    let loaded = cache.load("acme/webapp", february()).unwrap();
    assert_eq!(loaded[0], pull(7, &events));
}

#[test]
fn a_month_file_is_private_and_named_after_the_repository_and_month() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());

    cache.store(
        "acme/webapp",
        february(),
        &[pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])],
    );

    let file = dir.path().join("acme/webapp/2027-02.json");
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_month_file_is_replaced_whole_and_never_written_through() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let elsewhere = dir.path().join("elsewhere");
    fs::write(&elsewhere, "kept").unwrap();
    fs::create_dir_all(dir.path().join("acme/webapp")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.path().join("acme/webapp/2027-02.json")).unwrap();

    cache.store(
        "acme/webapp",
        february(),
        &[pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])],
    );

    assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "kept");
    assert_eq!(cache.load("acme/webapp", february()).unwrap().len(), 1);
    assert_eq!(
        fs::read_dir(dir.path().join("acme/webapp"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn a_month_with_no_file_loads_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());

    assert_eq!(cache.load("acme/webapp", february()), None);
}

#[test]
fn a_file_written_before_commits_were_kept_apart_from_pushes_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    cache.store(
        "acme/webapp",
        february(),
        &[pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])],
    );
    let file = dir.path().join("acme/webapp/2027-02.json");
    let older = fs::read_to_string(&file)
        .unwrap()
        .replace("\"version\":4", "\"version\":3");
    fs::write(&file, older).unwrap();

    assert_eq!(cache.load("acme/webapp", february()), None);
}

#[test]
fn a_file_that_does_not_parse_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let file = dir.path().join("acme/webapp/2027-02.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "{\"version\":1,\"pul").unwrap();

    assert_eq!(cache.load("acme/webapp", february()), None);
}

#[test]
fn a_cache_that_cannot_be_written_is_a_silent_no_op() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    fs::write(&blocked, "").unwrap();
    let cache = HealthCache::new(blocked);

    cache.store(
        "acme/webapp",
        february(),
        &[pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])],
    );

    assert_eq!(cache.load("acme/webapp", february()), None);
}

#[test]
fn a_repository_name_that_is_not_owner_and_name_is_never_cached() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().join("health"));
    let pulls = [pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])];

    cache.store("../webapp", february(), &pulls);
    cache.store("webapp", february(), &pulls);
    cache.store("acme/web/app", february(), &pulls);

    assert!(!dir.path().join("webapp").exists());
    assert!(!dir.path().join("health").exists());
}

#[test]
fn forgetting_a_span_deletes_every_month_it_overlaps_and_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let pulls = [pull(7, &[(EventKind::Queued, "2027-01-03T00:00:00Z")])];
    let months = [
        "2027-01-03T00:00:00Z",
        "2027-02-03T00:00:00Z",
        "2027-03-03T00:00:00Z",
    ];
    for at in months {
        cache.store("acme/webapp", Month::of(time(at)), &pulls);
    }
    cache.store("acme/other", february(), &pulls);

    cache.forget(
        "acme/webapp",
        time("2027-01-31T22:00:00Z"),
        time("2027-02-28T22:00:00Z"),
    );

    assert!(dir.path().join("acme/webapp/2027-03.json").exists());
    assert!(!dir.path().join("acme/webapp/2027-02.json").exists());
    assert!(!dir.path().join("acme/webapp/2027-01.json").exists());
    assert!(dir.path().join("acme/other/2027-02.json").exists());
}

#[test]
fn forgetting_a_span_deletes_the_temporary_files_a_quit_during_a_save_left() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let pulls = [pull(7, &[(EventKind::Queued, "2027-02-03T00:00:00Z")])];
    cache.store("acme/webapp", february(), &pulls);
    cache.store("acme/other", february(), &pulls);
    fs::write(dir.path().join("acme/webapp/2027-02.json.4242.tmp"), "{").unwrap();
    fs::write(dir.path().join("acme/webapp/2026-07.json.4243.tmp"), "{").unwrap();
    fs::write(dir.path().join("acme/other/2027-02.json.4244.tmp"), "{").unwrap();

    cache.forget(
        "acme/webapp",
        time("2027-01-31T22:00:00Z"),
        time("2027-02-28T22:00:00Z"),
    );

    assert!(
        !dir.path()
            .join("acme/webapp/2027-02.json.4242.tmp")
            .exists()
    );
    assert!(
        !dir.path()
            .join("acme/webapp/2026-07.json.4243.tmp")
            .exists()
    );
    assert!(dir.path().join("acme/other/2027-02.json.4244.tmp").exists());
}

fn february() -> Month {
    Month::of(time("2027-02-14T12:00:00Z"))
}

fn time(at: &str) -> SystemTime {
    parse_timestamp(at).unwrap()
}

fn pull(number: u64, events: &[(EventKind, &str)]) -> Pull {
    let mut pull = Pull {
        number,
        events: events
            .iter()
            .map(|(kind, at)| health_event(time(at), *kind))
            .collect(),
        ..Default::default()
    };
    pull.url = format!("https://github.com/acme/webapp/pull/{number}");
    pull
}
