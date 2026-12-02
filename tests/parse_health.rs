use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::model::health::{Period, last_kick, parse_page, totals};

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

#[test]
fn a_page_reads_the_count_the_cursor_and_every_pull_request() {
    let page = page();

    assert_eq!(page.count, 5);
    assert_eq!(page.after.as_deref(), Some("Y3Vyc29yOjU="));
    assert_eq!(page.pulls.len(), 5);
    assert_eq!(page.pulls[0].number, 301);
    assert_eq!(page.pulls[0].url, "https://github.com/acme/webapp/pull/301");
}

#[test]
fn the_last_page_has_no_cursor() {
    let value = serde_json::json!({"data": {"search": {"issueCount": 0,
        "pageInfo": {"hasNextPage": false, "endCursor": "abc"}, "nodes": []}}});

    let page = parse_page(&value).unwrap();

    assert_eq!(page.after, None);
}

#[test]
fn an_answer_without_a_search_is_an_error() {
    let value = serde_json::json!({"errors": [{"message": "boom"}]});

    assert!(parse_page(&value).is_err());
}

#[test]
fn the_totals_of_a_day_count_each_kind_of_event_inside_it() {
    let page = page();

    let day = totals(&page.pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.queued, 7);
    assert_eq!(day.kicked, 3);
    assert_eq!(day.merged, 3);
    assert_eq!(day.removed, 3);
    assert_eq!(day.unchanged, 1);
}

#[test]
fn the_totals_of_an_hour_count_a_kick_merged_unchanged_after_the_hour() {
    let page = page();
    let six = midnight() + 6 * 3600;

    let hour = totals(&page.pulls, at(six), at(six + 3600));

    assert_eq!(hour.queued, 3);
    assert_eq!(hour.kicked, 2);
    assert_eq!(hour.merged, 0);
    assert_eq!(hour.removed, 0);
    assert_eq!(hour.unchanged, 1);
}

#[test]
fn the_kick_rate_is_kicked_over_queued() {
    let page = page();

    let day = totals(&page.pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.rate(), Some("42.9%".to_string()));
}

#[test]
fn no_kick_rate_without_a_pull_request_queued() {
    let page = page();

    let night = totals(
        &page.pulls,
        at(midnight() + 20 * 3600),
        at(midnight() + DAY),
    );

    assert_eq!(night.rate(), None);
}

#[test]
fn the_last_kick_of_a_span_names_its_pull_request() {
    let page = page();

    let last = last_kick(&page.pulls, at(midnight()), at(midnight() + DAY)).unwrap();

    assert_eq!(last.number, 302);
}

#[test]
fn no_last_kick_where_nothing_was_kicked() {
    let page = page();

    assert!(
        last_kick(
            &page.pulls,
            at(midnight() + 4 * 3600),
            at(midnight() + 6 * 3600)
        )
        .is_none()
    );
}

#[test]
fn a_period_starts_at_local_midnight_monday_or_the_first() {
    let now = at(NOW);

    assert_eq!(Period::Today.start(now, 0), at(midnight()));
    assert_eq!(Period::Week.start(now, 0), at(midnight() - 4 * DAY));
    assert_eq!(Period::Month.start(now, 0), at(midnight() - 14 * DAY));
}

#[test]
fn a_period_starts_by_the_local_clock() {
    let now = at(NOW);

    assert_eq!(
        Period::Today.start(now, -5 * 3600),
        at(midnight() + 5 * 3600)
    );
    assert_eq!(
        Period::Today.start(now, 10 * 3600),
        at(midnight() - DAY + 14 * 3600)
    );
}

#[test]
fn a_period_ends_a_day_a_week_or_a_month_after_it_starts() {
    let now = at(NOW);

    assert_eq!(Period::Today.end(now, 0), at(midnight() + DAY));
    assert_eq!(Period::Week.end(now, 0), at(midnight() + 3 * DAY));
    assert_eq!(Period::Month.end(now, 0), at(midnight() + 17 * DAY));
}

#[test]
fn the_periods_are_named_as_the_popup_reads_them() {
    assert_eq!(Period::Today.label(), "today");
    assert_eq!(Period::Week.label(), "this week");
    assert_eq!(Period::Month.label(), "this month");
}

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

fn page() -> conveyor::model::health::Page {
    let value: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/health.json")).unwrap();
    parse_page(&value).unwrap()
}

fn midnight() -> u64 {
    NOW - NOW % DAY
}
