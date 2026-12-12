use conveyor::model::deployed::Comparison;
use conveyor::model::history::{FirstParents, UNKNOWN_COMMIT};
use conveyor::model::prs::parse_timestamp;
use serde_json::{Value, json};

const BASE: &str = "b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0";

#[test]
fn a_build_on_the_first_parent_line_counts_only_its_first_parent_commits() {
    let mut walk = FirstParents::new(BASE, "m3");

    walk.read(&page(
        Some("2026-11-01T10:00:00Z"),
        &[
            ("m3", "m2", "2026-11-04T10:00:00Z"),
            ("b4", "b3", "2026-11-03T12:00:00Z"),
            ("b3", BASE, "2026-11-03T11:00:00Z"),
            ("m2", "m1", "2026-11-03T10:00:00Z"),
            ("b2", "b1", "2026-11-02T12:00:00Z"),
            ("m1", BASE, "2026-11-02T10:00:00Z"),
            ("b1", BASE, "2026-11-01T12:00:00Z"),
        ],
        None,
    ))
    .unwrap();

    assert_eq!(
        walk.comparison(),
        Some(Comparison::Behind {
            by: 3,
            since: parse_timestamp("2026-11-02T10:00:00Z"),
        })
    );
}

#[test]
fn an_upper_case_sha_is_found_among_github_s_lower_case_oids() {
    let mut walk = FirstParents::new(&BASE.to_uppercase(), "M2");

    walk.read(&page(
        Some("2026-11-01T10:00:00Z"),
        &[
            ("m2", "m1", "2026-11-03T10:00:00Z"),
            ("m1", BASE, "2026-11-02T10:00:00Z"),
        ],
        Some("m2 1"),
    ))
    .unwrap();

    assert_eq!(
        walk.comparison(),
        Some(Comparison::Behind {
            by: 2,
            since: parse_timestamp("2026-11-02T10:00:00Z"),
        })
    );
}

#[test]
fn a_walk_that_needs_the_next_page_asks_for_it() {
    let mut walk = FirstParents::new(BASE, "m3");

    walk.read(&page(
        Some("2026-11-01T10:00:00Z"),
        &[
            ("m3", "m2", "2026-11-04T10:00:00Z"),
            ("m2", "m1", "2026-11-03T10:00:00Z"),
        ],
        Some("m3 1"),
    ))
    .unwrap();
    let first = walk.comparison();
    let after = walk.after().map(str::to_string);
    walk.read(&page(
        Some("2026-11-01T10:00:00Z"),
        &[("m1", BASE, "2026-11-02T10:00:00Z")],
        None,
    ))
    .unwrap();

    assert_eq!(first, None);
    assert_eq!(after.as_deref(), Some("m3 1"));
    assert_eq!(
        walk.comparison(),
        Some(Comparison::Behind {
            by: 3,
            since: parse_timestamp("2026-11-02T10:00:00Z"),
        })
    );
}

#[test]
fn a_sha_off_the_first_parent_line_is_off_the_branch_once_the_line_is_older_than_it() {
    let mut walk = FirstParents::new(BASE, "m2");

    walk.read(&page(
        Some("2026-11-02T11:00:00Z"),
        &[
            ("m2", "m1", "2026-11-03T10:00:00Z"),
            ("m1", "m0", "2026-11-02T10:00:00Z"),
        ],
        Some("m2 1"),
    ))
    .unwrap();

    assert_eq!(walk.comparison(), Some(Comparison::OffBranch));
}

#[test]
fn a_sha_committed_after_the_oldest_loaded_build_is_newer() {
    let mut walk = FirstParents::new(BASE, "m2");

    walk.read(&page(
        Some("2026-11-05T10:00:00Z"),
        &[("m2", "m1", "2026-11-03T10:00:00Z")],
        Some("m2 1"),
    ))
    .unwrap();

    assert_eq!(walk.comparison(), Some(Comparison::Newer));
}

#[test]
fn a_history_that_ends_without_the_sha_is_off_the_branch() {
    let mut walk = FirstParents::new(BASE, "m2");

    walk.read(&page(None, &[("m2", "m1", "2026-11-03T10:00:00Z")], None))
        .unwrap();

    assert_eq!(walk.comparison(), Some(Comparison::OffBranch));
}

#[test]
fn the_oldest_loaded_build_itself_is_behind_by_nothing() {
    let mut walk = FirstParents::new(BASE, BASE);

    walk.read(&page(
        Some("2026-11-01T10:00:00Z"),
        &[(BASE, "m0", "2026-11-01T10:00:00Z")],
        Some("x 1"),
    ))
    .unwrap();

    assert_eq!(
        walk.comparison(),
        Some(Comparison::Behind { by: 0, since: None })
    );
}

#[test]
fn a_sha_github_does_not_know_is_an_error_that_says_so() {
    let mut walk = FirstParents::new(BASE, "m2");
    let mut answer = page(None, &[], None);
    answer["data"]["repository"]["base"] = Value::Null;

    let read = walk.read(&answer);

    assert_eq!(read, Err(format!("{UNKNOWN_COMMIT} b0b0b0b0")));
}

fn page(base_date: Option<&str>, nodes: &[(&str, &str, &str)], next: Option<&str>) -> Value {
    json!({
        "data": {
            "repository": {
                "base": {"committedDate": base_date},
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
