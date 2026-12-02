use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::config::{MergeMethod, UpdateMethod};
use conveyor::model::prs::{BranchUpdate, StatusChange};
use conveyor::sources::failure::Failure;
use conveyor::sources::github::{Github, Variable};
use conveyor::sources::health::{HEALTH_QUERY, fetch_health};
use serde_json::{Value, json};

const NOW: u64 = 1_800_000_000;
const SINCE: &str = "2027-01-15T00:00:00+00:00";
const MID: &str = "2027-01-15T04:00:00+00:00";
const ENDED: &str = "2027-01-15T02:00:00+00:00";

#[test]
fn a_period_under_the_search_cap_is_read_page_by_page() {
    let gh = Searches::new(|_, after| match after {
        None => Ok(page(150, Some("c1"), &[1, 2])),
        Some(_) => Ok(page(150, None, &[3])),
    });
    let mut progress = Vec::new();

    let pulls = fetch_health(
        &gh,
        "acme/webapp",
        midnight(),
        None,
        at(NOW),
        &mut |done, total| {
            progress.push((done, total));
        },
    )
    .unwrap();

    let asked = gh.asked.borrow().clone();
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
    assert_eq!(progress[0], (1, 2));
    assert_eq!(progress[1], (2, 2));
}

#[test]
fn a_window_over_the_search_cap_is_split_in_two_newest_first() {
    let gh = Searches::new(|q, _| {
        if q.ends_with(&format!(">={SINCE}")) {
            Ok(page(1500, Some("c1"), &[1]))
        } else if q.ends_with(&format!(">={MID}")) {
            Ok(page(1, None, &[2]))
        } else {
            Ok(page(1, None, &[3]))
        }
    });
    let mut progress = Vec::new();

    let pulls = fetch_health(
        &gh,
        "acme/webapp",
        midnight(),
        None,
        at(NOW),
        &mut |done, total| {
            progress.push((done, total));
        },
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(pulls.len(), 2);
    assert_eq!(pulls[0].number, 2);
    assert_eq!(pulls[1].number, 3);
    assert_eq!(queries.len(), 3);
    assert_eq!(
        queries[0],
        format!("repo:acme/webapp is:pr updated:>={SINCE}")
    );
    assert_eq!(
        queries[1],
        format!("repo:acme/webapp is:pr updated:>={MID}")
    );
    assert_eq!(
        queries[2],
        format!("repo:acme/webapp is:pr updated:{SINCE}..{MID}")
    );
    assert_eq!(progress.len(), 3);
    assert_eq!(progress[0], (1, 3));
    assert_eq!(progress[1], (2, 3));
    assert_eq!(progress[2], (3, 3));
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

    let pulls = fetch_health(
        &gh,
        "acme/webapp",
        midnight(),
        None,
        at(NOW),
        &mut |_, _| {},
    )
    .unwrap();

    assert_eq!(pulls.len(), 1);
    assert_eq!(pulls[0].number, 7);
}

#[test]
fn a_window_of_a_minute_is_not_split_and_stops_at_ten_pages() {
    let gh = Searches::new(|_, _| Ok(page(5000, Some("more"), &[1])));

    fetch_health(
        &gh,
        "acme/webapp",
        at(NOW - 30),
        None,
        at(NOW),
        &mut |_, _| {},
    )
    .unwrap();

    assert_eq!(gh.queries().len(), 10);
}

#[test]
fn a_failed_call_fails_the_reading() {
    let gh = Searches::new(|_, _| Err("HTTP 502".to_string().into()));

    let result = fetch_health(
        &gh,
        "acme/webapp",
        midnight(),
        None,
        at(NOW),
        &mut |_, _| {},
    );

    assert_eq!(result.unwrap_err().to_string(), "HTTP 502");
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

    fetch_health(
        &gh,
        "acme/webapp",
        midnight(),
        Some(midnight() + Duration::from_secs(2 * 3600)),
        at(NOW),
        &mut |_, _| {},
    )
    .unwrap();

    let queries = gh.queries();
    assert_eq!(queries.len(), 3);
    assert_eq!(
        queries[0],
        format!("repo:acme/webapp is:pr updated:>={SINCE} created:<={ENDED}")
    );
    assert_eq!(
        queries[1],
        format!("repo:acme/webapp is:pr updated:>={MID} created:<={ENDED}")
    );
    assert_eq!(
        queries[2],
        format!("repo:acme/webapp is:pr updated:{SINCE}..{MID} created:<={ENDED}")
    );
}

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

fn midnight() -> SystemTime {
    at(NOW - NOW % 86_400)
}

type Answer = Box<dyn Fn(&str, Option<&str>) -> Result<Value, Failure>>;

struct Searches {
    asked: RefCell<Vec<(String, Option<String>)>>,
    answer: Answer,
}

impl Searches {
    fn new(answer: impl Fn(&str, Option<&str>) -> Result<Value, Failure> + 'static) -> Self {
        Self {
            asked: RefCell::default(),
            answer: Box::new(answer),
        }
    }

    fn queries(&self) -> Vec<String> {
        self.asked.borrow().iter().map(|(q, _)| q.clone()).collect()
    }
}

fn text<'a>(vars: &'a [(&str, Variable)], name: &str) -> Option<&'a str> {
    vars.iter().find_map(|(key, value)| match value {
        Variable::Text(text) if *key == name => Some(text.as_str()),
        _ => None,
    })
}

impl Github for Searches {
    fn graphql(&self, query: &str, vars: &[(&str, Variable)]) -> Result<Value, Failure> {
        assert_eq!(query, HEALTH_QUERY);
        let q = text(vars, "q").unwrap_or_default().to_string();
        let after = text(vars, "after").map(str::to_string);
        self.asked.borrow_mut().push((q.clone(), after.clone()));
        (self.answer)(&q, after.as_deref())
    }

    fn rest(&self, _: &str) -> Result<Value, Failure> {
        Err("no rest".to_string().into())
    }

    fn current_repo(&self) -> Result<String, Failure> {
        Err("no repo".to_string().into())
    }

    fn log_failed(&self, _: &str, _: u64, _: u64) -> Result<String, Failure> {
        Err("no log".to_string().into())
    }

    fn rerun_failed(&self, _: &str, _: u64) -> Result<(), Failure> {
        Err("no rerun".to_string().into())
    }

    fn merge(&self, _: &str, _: u64, _: MergeMethod, _: &str) -> Result<(), Failure> {
        Err("no merge".to_string().into())
    }

    fn update_branch(&self, _: &str, _: u64, _: UpdateMethod) -> Result<BranchUpdate, Failure> {
        Err("no update".to_string().into())
    }

    fn change_status(&self, _: &str, _: u64, _: &StatusChange) -> Result<(), Failure> {
        Err("no status".to_string().into())
    }

    fn checkout(&self, _: &str, _: u64, _: Option<&Path>) -> Result<(), Failure> {
        Err("no checkout".to_string().into())
    }
}

fn page(count: u64, after: Option<&str>, numbers: &[u64]) -> Value {
    let nodes: Vec<Value> = numbers
        .iter()
        .map(|number| {
            json!({"number": number, "url": format!("https://github.com/acme/webapp/pull/{number}"),
                "timelineItems": {"nodes": []}})
        })
        .collect();
    json!({"data": {"search": {"issueCount": count,
        "pageInfo": {"hasNextPage": after.is_some(), "endCursor": after},
        "nodes": nodes}}})
}
