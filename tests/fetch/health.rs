use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use conveyor::app::{HealthKey, Input, News};
use conveyor::model::health::Period;
use conveyor::sources::failure::Failure;
use conveyor::sources::health::RateLimit;
use conveyor::sources::health_cache::HealthCache;
use conveyor::worker::{Pacing, read_health};

use crate::health_fake::{NOW, Searches, at, fetch, midnight, page, read, waiting};
use crate::support::health_key;
const SINCE: &str = "2027-01-15T00:00:00+00:00";
const MID: &str = "2027-01-15T04:00:00+00:00";
const ENDED: &str = "2027-01-15T02:00:00+00:00";

#[test]
fn a_period_under_the_search_cap_is_read_page_by_page() {
    let gh = Searches::new(|_, after| match after {
        None => Ok(page(150, Some("c1"), &[1, 2])),
        Some(_) => Ok(page(150, None, &[3])),
    });
    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    let progress = fetched.progress;

    let asked = gh.asked.lock().unwrap().clone();
    assert_eq!(pulls.len(), 3);
    assert_eq!(pulls[0].number, 1);
    assert_eq!(pulls[1].number, 2);
    assert_eq!(pulls[2].number, 3);
    assert_eq!(asked.len(), 2);
    assert_eq!(
        asked[0],
        (format!("repo:acme/webapp is:pr updated:>={SINCE}"), None)
    );
    assert_eq!(
        asked[1],
        (
            format!("repo:acme/webapp is:pr updated:>={SINCE}"),
            Some("c1".to_string())
        )
    );
    assert_eq!(progress.len(), 2);
    assert_eq!(progress[0], read(1, 2));
    assert_eq!(progress[1], read(2, 2));
}

#[test]
fn a_window_over_the_search_cap_is_split_in_two() {
    let gh = Searches::new(|q, _| {
        if q.ends_with(&format!(">={SINCE}")) {
            Ok(page(1500, Some("c1"), &[1]))
        } else if q.ends_with(&format!(">={MID}")) {
            Ok(page(1, None, &[2]))
        } else {
            Ok(page(1, None, &[3]))
        }
    });
    let fetched = fetch(&gh, midnight(), None);

    let pulls = fetched.result.unwrap().unwrap();
    let progress = fetched.progress;

    let queries = gh.queries();
    assert_eq!(pulls.len(), 2);
    assert_eq!(pulls[0].number, 2);
    assert_eq!(pulls[1].number, 3);
    assert_eq!(queries.len(), 3);
    assert_eq!(
        queries[0],
        format!("repo:acme/webapp is:pr updated:>={SINCE}")
    );
    assert!(queries.contains(&format!("repo:acme/webapp is:pr updated:>={MID}")));
    assert!(queries.contains(&format!("repo:acme/webapp is:pr updated:{SINCE}..{MID}")));
    assert_eq!(progress.len(), 3);
    assert_eq!(progress[0], read(1, 3));
    assert_eq!(progress[1], read(2, 3));
    assert_eq!(progress[2], read(3, 3));
}

#[test]
fn a_pull_request_found_in_two_windows_is_read_once() {
    let gh = Searches::new(|q, _| {
        if q.ends_with(&format!(">={SINCE}")) {
            Ok(page(1500, None, &[]))
        } else {
            Ok(page(1, None, &[7]))
        }
    });

    let pulls = fetch(&gh, midnight(), None).result.unwrap().unwrap();

    assert_eq!(pulls.len(), 1);
    assert_eq!(pulls[0].number, 7);
}

#[test]
fn a_window_of_a_minute_is_not_split_and_stops_at_ten_pages() {
    let gh = Searches::new(|_, _| Ok(page(5000, Some("more"), &[1])));

    fetch(&gh, at(NOW - 30), None).result.unwrap().unwrap();

    assert_eq!(gh.queries().len(), 10);
}

#[test]
fn a_window_of_a_minute_read_to_the_cap_leaves_the_reading_partial() {
    let gh = Searches::new(|_, _| Ok(page(5000, Some("more"), &[1])));

    let fetched = fetch(&gh, at(NOW - 30), None);

    assert!(!fetched.whole);
}

#[test]
fn a_reading_split_under_the_cap_is_whole() {
    let gh = Searches::new(|q, _| {
        if q.ends_with(&format!(">={SINCE}")) {
            Ok(page(1500, None, &[]))
        } else {
            Ok(page(1, None, &[7]))
        }
    });

    let fetched = fetch(&gh, midnight(), None);

    assert!(fetched.whole);
}

#[test]
fn a_failed_call_fails_the_reading() {
    let gh = Searches::new(|_, _| Err("HTTP 404".to_string().into()));

    let result = fetch(&gh, midnight(), None).result;

    assert_eq!(result.unwrap_err().to_string(), "HTTP 404");
}

#[test]
fn a_closed_period_searches_only_pull_requests_created_before_it_ended() {
    let gh = Searches::new(|q, _| {
        if q.contains(&format!("updated:>={SINCE}")) {
            Ok(page(1500, None, &[]))
        } else {
            Ok(page(1, None, &[4]))
        }
    });

    fetch(
        &gh,
        midnight(),
        Some(midnight() + Duration::from_secs(2 * 3600)),
    )
    .result
    .unwrap()
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 3);
    assert_eq!(
        queries[0],
        format!("repo:acme/webapp is:pr updated:>={SINCE} created:<={ENDED}")
    );
    assert!(queries.contains(&format!(
        "repo:acme/webapp is:pr updated:>={MID} created:<={ENDED}"
    )));
    assert!(queries.contains(&format!(
        "repo:acme/webapp is:pr updated:{SINCE}..{MID} created:<={ENDED}"
    )));
}

#[test]
fn a_reading_with_a_newer_one_waiting_is_skipped_before_its_first_call() {
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    let latest = Mutex::new(Some(health_key(Period::Week, midnight())));

    let input = read_health(
        &gh,
        today(),
        0,
        &pacing(&latest, &Mutex::default()),
        &|_| {},
    );

    assert_eq!(input, Input::Health(today(), News::Abandoned));
    assert!(gh.queries().is_empty());
}

#[test]
fn a_reading_with_a_newer_one_asked_for_while_it_reads_is_abandoned_between_calls() {
    let latest = Arc::new(Mutex::new(Some(today())));
    let newer = Arc::clone(&latest);
    let gh = Searches::new(move |_, _| {
        *newer.lock().unwrap() = Some(health_key(Period::Week, midnight()));
        Ok(page(150, Some("c1"), &[1]))
    });

    let input = read_health(
        &gh,
        today(),
        0,
        &pacing(&latest, &Mutex::default()),
        &|_| {},
    );

    assert_eq!(input, Input::Health(today(), News::Abandoned));
    assert_eq!(gh.queries().len(), 1);
}

#[test]
fn the_reading_on_screen_is_read_whole() {
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    let latest = Mutex::new(Some(today()));

    let input = read_health(
        &gh,
        today(),
        0,
        &pacing(&latest, &Mutex::default()),
        &|_| {},
    );

    let Input::Health(key, News::Read(Ok(pulls))) = input else {
        panic!("not a reading: {input:?}");
    };
    assert_eq!(key, today());
    assert_eq!(pulls.len(), 1);
}

#[test]
fn last_year_is_read_up_to_its_end() {
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    let last_year = health_key(Period::LastYear, at(1_767_225_600));
    let latest = Mutex::new(Some(last_year.clone()));

    read_health(
        &gh,
        last_year,
        0,
        &pacing(&latest, &Mutex::default()),
        &|_| {},
    );

    assert_eq!(
        gh.queries()[0],
        "repo:acme/webapp is:pr updated:>=2026-01-01T00:00:00+00:00 created:<=2027-01-01T00:00:00+00:00"
    );
}

#[test]
fn the_worker_keeps_the_months_it_read_whole() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    let last_year = health_key(Period::LastYear, at(1_767_225_600));
    let latest = Mutex::new(Some(last_year.clone()));

    read_health(
        &gh,
        last_year,
        0,
        &Pacing {
            cache: Some(&cache),
            ..pacing(&latest, &Mutex::default())
        },
        &|_| {},
    );

    assert!(dir.path().join("acme/webapp/2026-12.json").exists());
}

#[test]
fn the_reading_is_shown_before_the_worker_looks_for_pull_requests_updated_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let cache = HealthCache::new(dir.path().to_path_buf());
    let shown = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&shown);
    let shown_first = Arc::new(Mutex::new(None));
    let first = Arc::clone(&shown_first);
    let gh = Searches::new(move |q, _| {
        if q.contains("updated:>=2027-01-15T07:55:00+00:00") {
            *first.lock().unwrap() = Some(seen.load(Ordering::SeqCst));
        }
        Ok(page(1, None, &[1]))
    });
    let last_year = health_key(Period::LastYear, at(1_767_225_600));
    let latest = Mutex::new(Some(last_year.clone()));

    let input = read_health(
        &gh,
        last_year.clone(),
        0,
        &Pacing {
            cache: Some(&cache),
            ..pacing(&latest, &Mutex::default())
        },
        &|input| {
            if matches!(input, Input::Health(_, News::Read(Ok(_)))) {
                shown.store(true, Ordering::SeqCst);
            }
        },
    );

    assert_eq!(*shown_first.lock().unwrap(), Some(true));
    assert_eq!(input, Input::Health(last_year, News::Kept));
}

#[test]
fn a_reading_waiting_for_the_rate_limit_says_so() {
    let calls = AtomicUsize::new(0);
    let gh = Searches::new(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(Failure::said_by_gh(
            "GraphQL: API rate limit exceeded for user ID 1.".into(),
        )),
        _ => Ok(page(1, None, &[1])),
    });
    let latest = Mutex::new(Some(today()));
    let reports = Mutex::new(Vec::new());

    read_health(
        &gh,
        today(),
        0,
        &pacing(&latest, &Mutex::default()),
        &|input| {
            reports.lock().unwrap().push(input);
        },
    );

    let reports = reports.into_inner().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(
        reports[0],
        Input::Health(today(), News::Progress(waiting(0, 1)))
    );
    assert_eq!(
        reports[1],
        Input::Health(today(), News::Progress(read(1, 1)))
    );
}

#[test]
fn a_reading_asked_for_during_a_limit_waits_out_the_limit_the_one_before_it_met() {
    let latest = Mutex::new(Some(today()));
    let rate_limit = Mutex::default();
    let limited = Searches::new(|_, _| {
        Err(Failure::said_by_gh(
            "GraphQL: API rate limit exceeded for user ID 1.".into(),
        ))
    });
    let dropped =
        |_: Duration| *latest.lock().unwrap() = Some(health_key(Period::Week, midnight()));
    read_health(
        &limited,
        today(),
        0,
        &Pacing {
            wait: &dropped,
            ..pacing(&latest, &rate_limit)
        },
        &|_| {},
    );
    *latest.lock().unwrap() = Some(today());
    let gh = Searches::new(|_, _| Ok(page(1, None, &[1])));
    let waits = Mutex::new(Vec::new());

    read_health(
        &gh,
        today(),
        0,
        &Pacing {
            wait: &|wait| waits.lock().unwrap().push(wait),
            ..pacing(&latest, &rate_limit)
        },
        &|_| {},
    );

    assert_eq!(
        waits.into_inner().unwrap().iter().sum::<Duration>(),
        Duration::from_secs(60)
    );
    assert_eq!(gh.queries().len(), 1);
}

fn today() -> HealthKey {
    health_key(Period::Today, midnight())
}

fn no_wait(_: Duration) {}

fn pacing<'a>(
    latest: &'a Mutex<Option<HealthKey>>,
    rate_limit: &'a Mutex<RateLimit>,
) -> Pacing<'a> {
    Pacing {
        latest,
        rate_limit,
        now: &|| at(NOW),
        wait: &no_wait,
        cache: None,
        asked: Box::leak(Box::default()),
    }
}
