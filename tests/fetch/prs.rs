use std::io;

use conveyor::config::{Config, PrsTab};
use conveyor::sources::fetch::fetch_prs;
use conveyor::sources::github::Variable;

use crate::fakes::FakeGithub;

#[test]
fn fetch_prs_runs_the_configured_search_and_parses_the_rows() {
    let gh = FakeGithub::with_response(Ok(serde_json::from_str(include_str!(
        "../fixtures/prs.json"
    ))
    .unwrap()));
    let mut config = Config::default();
    config.prs.query = "is:pr involves:@me".to_string();
    config.prs.limit = 7;

    let prs = fetch_prs(&gh, &config, 0, 1).unwrap().prs;

    assert_eq!(prs.len(), 1);
    assert_eq!(prs[0].number, 1);
    let calls = gh.calls.borrow();
    assert!(
        calls[0]
            .0
            .contains("search(query: $q, type: ISSUE_ADVANCED, first: $first, after: $after)")
    );
    assert_eq!(
        calls[0].1,
        vec![
            ("q".to_string(), Variable::from("is:pr involves:@me")),
            ("first".to_string(), Variable::from(7usize)),
        ]
    );
}

#[test]
fn fetch_prs_runs_the_search_of_the_tab_it_is_asked_for() {
    let gh = FakeGithub::with_response(Ok(serde_json::from_str(include_str!(
        "../fixtures/prs.json"
    ))
    .unwrap()));
    let mut config = Config::default();
    config.prs.limit = 7;
    config.prs.tab = vec![
        tab("mine", "is:pr author:@me", None),
        tab("review", "is:pr review-requested:@me", Some(3)),
    ];

    fetch_prs(&gh, &config, 1, 1).unwrap();

    let calls = gh.calls.borrow();
    assert_eq!(
        calls[0].1,
        vec![
            (
                "q".to_string(),
                Variable::from("is:pr review-requested:@me")
            ),
            ("first".to_string(), Variable::from(3usize)),
        ]
    );
}

#[test]
fn a_tab_without_a_limit_fetches_the_my_prs_limit() {
    let gh = FakeGithub::with_response(Ok(serde_json::from_str(include_str!(
        "../fixtures/prs.json"
    ))
    .unwrap()));
    let mut config = Config::default();
    config.prs.limit = 7;
    config.prs.tab = vec![tab("mine", "is:pr author:@me", None)];

    fetch_prs(&gh, &config, 0, 1).unwrap();

    let calls = gh.calls.borrow();
    assert_eq!(calls[0].1[1], ("first".to_string(), Variable::from(7usize)));
}

#[test]
fn a_tab_past_the_last_is_an_error_and_asks_nothing() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));

    let err = fetch_prs(&gh, &Config::default(), 1, 1).unwrap_err();

    assert_eq!(err.to_string(), "no My PRs tab 2");
    assert!(gh.calls.borrow().is_empty());
}

#[test]
fn fetch_prs_turns_gh_errors_into_a_message() {
    let gh = FakeGithub::with_response(Err(io::Error::other("gh: HTTP 401: Bad credentials")));

    let err = fetch_prs(&gh, &Config::default(), 0, 1).unwrap_err();

    assert_eq!(err.to_string(), "gh: HTTP 401: Bad credentials");
}

#[test]
fn fetch_prs_asks_which_workflow_run_each_check_came_from() {
    let gh = FakeGithub::with_response(Ok(serde_json::from_str(include_str!(
        "../fixtures/prs.json"
    ))
    .unwrap()));

    fetch_prs(&gh, &Config::default(), 0, 1).unwrap();

    let calls = gh.calls.borrow();
    assert!(
        calls[0].0.contains(
            "databaseId checkSuite { conclusion app { slug } workflowRun { databaseId event workflow { name } } }"
        ),
        "{}",
        calls[0].0
    );
}

#[test]
fn fetch_prs_reads_every_page_of_a_pull_requests_checks() {
    let check = |id: u64, status: &str| {
        serde_json::json!({"name": "test", "status": status, "conclusion": null, "detailsUrl": "",
            "databaseId": id, "checkSuite": {"workflowRun": {"event": "pull_request", "workflow": {"name": "CI"}}}})
    };
    let mut gh = FakeGithub::with_response(Ok(serde_json::json!({"data": {"search": {"nodes": [
        {"id": "PR_1", "number": 1, "statusCheckRollup": {"state": "PENDING", "contexts": {
            "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
            "nodes": [check(1, "COMPLETED")]}}}
    ]}}})));
    gh.graphql_routes = vec![(
        "node(id: $id)".to_string(),
        serde_json::json!({"data": {"node": {"statusCheckRollup": {"contexts": {
            "pageInfo": {"hasNextPage": false, "endCursor": "c2"},
            "nodes": [check(2, "IN_PROGRESS")]}}}}}),
    )];

    let prs = fetch_prs(&gh, &Config::default(), 0, 1).unwrap().prs;

    assert_eq!(prs[0].checks_detail.len(), 1);
    assert_eq!(
        prs[0].checks_detail[0].conclusion,
        conveyor::model::prs::CheckConclusion::Pending
    );
    let calls = gh.calls.borrow();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[1].1,
        vec![
            ("id".to_string(), Variable::from("PR_1")),
            ("after".to_string(), Variable::from("c1")),
        ]
    );
}

#[test]
fn fetch_prs_reads_the_pages_it_is_asked_for_chained_by_cursor() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(46, &[1, 2], Some("c2"))),
        Ok(page(46, &[3, 4], Some("c4"))),
    ]);
    let mut config = Config::default();
    config.prs.limit = 2;

    let listed = fetch_prs(&gh, &config, 0, 2).unwrap();

    assert_eq!(listed.prs.len(), 4);
    assert_eq!(listed.prs[2].number, 3);
    assert_eq!(listed.total, 46);
    assert!(listed.more);
    assert_eq!(listed.pages, 2);
    let calls = gh.calls.borrow();
    assert_eq!(calls.len(), 2);
    assert!(!calls[0].1.iter().any(|(name, _)| name == "after"));
    assert_eq!(calls[1].1[2], ("after".to_string(), Variable::from("c2")));
}

#[test]
fn each_row_carries_the_page_it_was_read_on() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(46, &[1, 2], Some("c2"))),
        Ok(page(46, &[2, 3], Some("c4"))),
    ]);

    let listed = fetch_prs(&gh, &Config::default(), 0, 2).unwrap();

    assert_eq!(listed.prs[0].page, 0);
    assert_eq!(listed.prs[1].page, 0);
    assert_eq!(listed.prs[2].page, 1);
}

#[test]
fn fetch_prs_stops_at_the_last_page() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages
        .borrow_mut()
        .extend([Ok(page(3, &[1, 2], Some("c2"))), Ok(page(3, &[3], None))]);

    let listed = fetch_prs(&gh, &Config::default(), 0, 5).unwrap();

    assert_eq!(listed.prs.len(), 3);
    assert!(!listed.more);
    assert_eq!(listed.pages, 2);
    assert_eq!(gh.calls.borrow().len(), 2);
}

#[test]
fn a_pull_request_on_two_pages_is_listed_once() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(4, &[1, 2], Some("c2"))),
        Ok(page(4, &[2, 3], Some("c4"))),
    ]);

    let listed = fetch_prs(&gh, &Config::default(), 0, 2).unwrap();

    assert_eq!(listed.prs.len(), 3);
    assert_eq!(listed.prs[2].number, 3);
}

#[test]
fn a_failed_later_page_delivers_the_pages_that_loaded_with_its_failure() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(46, &[1, 2], Some("c2"))),
        Err("gh: HTTP 504".to_string().into()),
    ]);

    let listed = fetch_prs(&gh, &Config::default(), 0, 3).unwrap();

    assert_eq!(listed.prs.len(), 2);
    assert_eq!(listed.pages, 1);
    assert!(listed.more);
    assert_eq!(listed.total, 46);
    assert_eq!(
        listed.failure.map(|failure| failure.to_string()),
        Some("gh: HTTP 504".to_string())
    );
    assert_eq!(gh.calls.borrow().len(), 2);
}

#[test]
fn a_later_page_that_does_not_parse_delivers_the_pages_that_loaded_with_its_failure() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages.borrow_mut().extend([
        Ok(page(46, &[1, 2], Some("c2"))),
        Ok(serde_json::json!({"data": {}})),
    ]);

    let listed = fetch_prs(&gh, &Config::default(), 0, 2).unwrap();

    assert_eq!(listed.prs.len(), 2);
    assert_eq!(listed.pages, 1);
    assert!(listed.more);
    assert_eq!(
        listed.failure.map(|failure| failure.to_string()),
        Some("gh response has no data.search.nodes".to_string())
    );
}

#[test]
fn a_first_page_that_does_not_parse_fails_the_fetch() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages
        .borrow_mut()
        .push_back(Ok(serde_json::json!({"data": {}})));

    let err = fetch_prs(&gh, &Config::default(), 0, 2).unwrap_err();

    assert_eq!(err.to_string(), "gh response has no data.search.nodes");
}

#[test]
fn a_failed_first_page_fails_the_fetch() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    gh.graphql_pages
        .borrow_mut()
        .push_back(Err("gh: HTTP 504".to_string().into()));

    let err = fetch_prs(&gh, &Config::default(), 0, 2).unwrap_err();

    assert_eq!(err.to_string(), "gh: HTTP 504");
}

#[test]
fn a_search_without_an_issue_count_counts_its_rows() {
    let gh = FakeGithub::with_response(Ok(serde_json::Value::Null));
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/prs.json")).unwrap();
    value["data"]["search"]
        .as_object_mut()
        .unwrap()
        .remove("issueCount");
    gh.graphql_pages.borrow_mut().push_back(Ok(value));

    let listed = fetch_prs(&gh, &Config::default(), 0, 1).unwrap();

    assert_eq!(listed.total, 1);
}

fn page(total: u64, numbers: &[u64], next: Option<&str>) -> serde_json::Value {
    let nodes: Vec<serde_json::Value> = numbers
        .iter()
        .map(|number| {
            serde_json::json!({"number": number, "title": format!("PR {number}"),
                "url": format!("https://github.com/acme/webapp/pull/{number}"),
                "repository": {"nameWithOwner": "acme/webapp"}})
        })
        .collect();
    serde_json::json!({"data": {"search": {
        "issueCount": total,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": nodes,
    }}})
}

fn tab(name: &str, query: &str, limit: Option<usize>) -> PrsTab {
    PrsTab {
        name: name.to_string(),
        query: query.to_string(),
        limit,
    }
}
