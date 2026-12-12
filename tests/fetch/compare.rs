use std::time::{Duration, UNIX_EPOCH};

use conveyor::model::deployed::Comparison;
use conveyor::sources::failure::{Failure, FailureKind};
use conveyor::sources::fetch::fetch_compare;
use conveyor::sources::github::Variable;
use serde_json::{Value, json};

use crate::fakes::FakeGithub;

const BASE: &str = "b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0";

#[test]
fn fetch_compare_walks_github_s_history_a_page_at_a_time_without_a_file_diff() {
    let gh = FakeGithub::with_response(Ok(Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(&[("m3", "m2", "2026-11-04T10:00:00Z")], Some("m3 0"))),
        Ok(page(&[("m2", BASE, "2026-11-03T10:00:00Z")], None)),
    ]);

    let comparison = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap();

    assert_eq!(
        comparison,
        Comparison::Behind {
            by: 2,
            since: conveyor::model::prs::parse_timestamp("2026-11-03T10:00:00Z"),
        }
    );
    let calls = gh.calls.borrow().clone();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].0.contains("history(first: 100"), "{}", calls[0].0);
    assert!(!calls[0].0.contains("files"), "{}", calls[0].0);
    assert_eq!(var(&calls[0].1, "owner"), Some(Variable::from("acme")));
    assert_eq!(var(&calls[0].1, "name"), Some(Variable::from("webapp")));
    assert_eq!(var(&calls[0].1, "base"), Some(Variable::from(BASE)));
    assert_eq!(var(&calls[0].1, "oldest"), Some(Variable::from("m3")));
    assert_eq!(var(&calls[0].1, "after"), None);
    assert_eq!(var(&calls[1].1, "after"), Some(Variable::from("m3 0")));
}

#[test]
fn fetch_compare_gives_up_after_ten_pages_with_a_sha_too_far_behind() {
    let mut gh = FakeGithub::with_response(Ok(Value::Null));
    gh.graphql_routes = vec![(
        "history(".to_string(),
        page(&[("m3", "m2", "2026-11-04T10:00:00Z")], Some("m3 0")),
    )];

    let comparison = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap();

    assert_eq!(comparison, Comparison::TooFar);
    assert_eq!(gh.calls.borrow().len(), 10);
}

#[test]
fn fetch_compare_turns_a_gh_error_into_a_message() {
    let gh = FakeGithub::with_response(Ok(Value::Null));
    gh.graphql_pages
        .borrow_mut()
        .push_back(Err("GraphQL: Something went wrong".to_string().into()));

    let error = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap_err();

    assert_eq!(error.to_string(), "GraphQL: Something went wrong");
    assert_eq!(error.resets_at(), None);
}

#[test]
fn fetch_compare_turns_an_unexpected_answer_into_a_message() {
    let gh = FakeGithub::with_response(Ok(json!({"data": {"repository": null}})));

    let error = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap_err();

    assert_eq!(
        error.to_string(),
        "unexpected history from GitHub: no repository"
    );
}

#[test]
fn a_rate_limited_compare_says_when_github_resets_the_limit_it_used_up() {
    let mut gh = FakeGithub::with_response(Ok(Value::Null));
    gh.graphql_pages.borrow_mut().push_back(Err(limited()));
    gh.rest_routes = vec![(
        "rate_limit".to_string(),
        json!({"resources": {"graphql": {"limit": 5000, "remaining": 0, "reset": 1_800_000_600}}}),
    )];

    let error = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap_err();

    assert_eq!(error.kind(), FailureKind::RateLimited);
    assert_eq!(
        error.resets_at(),
        Some(UNIX_EPOCH + Duration::from_secs(1_800_000_600))
    );
}

#[test]
fn a_rate_limit_with_calls_left_names_no_reset() {
    let mut gh = FakeGithub::with_response(Ok(Value::Null));
    gh.graphql_pages.borrow_mut().push_back(Err(limited()));
    gh.rest_routes = vec![(
        "rate_limit".to_string(),
        json!({"resources": {"graphql": {"limit": 5000, "remaining": 4000, "reset": 1_800_000_600}}}),
    )];

    let error = fetch_compare(&gh, "acme/webapp", BASE, "m3").unwrap_err();

    assert_eq!(error.kind(), FailureKind::RateLimited);
    assert_eq!(error.resets_at(), None);
}

fn limited() -> Failure {
    Failure::said_by_gh("GraphQL: API rate limit exceeded for user ID 1.".to_string())
}

fn var(vars: &[(String, Variable)], name: &str) -> Option<Variable> {
    vars.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

fn page(nodes: &[(&str, &str, &str)], next: Option<&str>) -> Value {
    json!({
        "data": {
            "repository": {
                "base": {"committedDate": "2026-11-01T10:00:00Z"},
                "oldest": {
                    "history": {
                        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
                        "nodes": nodes.iter().map(|(oid, parent, date)| json!({
                            "oid": oid,
                            "committedDate": date,
                            "parents": {"nodes": [{"oid": parent}]},
                        })).collect::<Vec<_>>(),
                    }
                }
            }
        }
    })
}
