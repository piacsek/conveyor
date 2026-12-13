use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conveyor::model::health::{Event, EventKind, Period, Pull, last_kick, parse_page, totals};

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
    assert_eq!(day.removed, 1);
    assert_eq!(day.still_queued, 0);
    assert_eq!(day.unchanged, 1);
    assert_eq!(day.skipped, 0);
}

#[test]
fn the_totals_of_an_hour_count_a_kick_merged_unchanged_after_the_hour() {
    let page = page();
    let six = midnight() + 6 * 3600;

    let hour = totals(&page.pulls, at(six), at(six + 3600));

    assert_eq!(hour.queued, 3);
    assert_eq!(hour.kicked, 2);
    assert_eq!(hour.merged, 1);
    assert_eq!(hour.removed, 0);
    assert_eq!(hour.still_queued, 0);
    assert_eq!(hour.unchanged, 1);
}

#[test]
fn each_add_lands_in_the_row_of_what_ended_it() {
    let pulls = vec![
        pull(1, &[(60, EventKind::Queued), (120, EventKind::LeftMerged)]),
        pull(2, &[(60, EventKind::Queued), (120, EventKind::Kicked)]),
        pull(3, &[(60, EventKind::Queued), (120, EventKind::Removed)]),
        open(pull(4, &[(60, EventKind::Queued)])),
    ];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.queued, 4);
    assert_eq!(day.merged, 1);
    assert_eq!(day.kicked, 1);
    assert_eq!(day.removed, 1);
    assert_eq!(day.still_queued, 1);
}

#[test]
fn an_add_in_the_span_is_judged_by_what_ended_it_after_the_span() {
    let pulls = vec![pull(
        1,
        &[(3000, EventKind::Queued), (4000, EventKind::LeftMerged)],
    )];

    let hour = totals(&pulls, at(midnight()), at(midnight() + 3600));

    assert_eq!(hour.queued, 1);
    assert_eq!(hour.merged, 1);
    assert_eq!(hour.still_queued, 0);
}

#[test]
fn a_merge_whose_add_came_before_the_span_is_in_no_row() {
    let pulls = vec![pull(
        1,
        &[
            (3000, EventKind::Queued),
            (4000, EventKind::LeftMerged),
            (4001, EventKind::Merged),
        ],
    )];

    let later = totals(&pulls, at(midnight() + 3600), at(midnight() + DAY));

    assert_eq!(later.queued, 0);
    assert_eq!(later.merged, 0);
    assert_eq!(later.skipped, 0);
}

#[test]
fn a_pull_request_kicked_and_merged_was_queued_twice() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Kicked),
            (180, EventKind::Queued),
            (240, EventKind::LeftMerged),
            (241, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.queued, 2);
    assert_eq!(day.kicked, 1);
    assert_eq!(day.merged, 1);
    assert_eq!(day.unchanged, 1);
    assert_eq!(day.skipped, 0);
}

#[test]
fn a_merge_beside_its_merged_removal_went_through_the_queue() {
    let pulls = vec![
        pull(
            1,
            &[
                (60, EventKind::Queued),
                (120, EventKind::LeftMerged),
                (122, EventKind::Merged),
            ],
        ),
        pull(
            2,
            &[
                (60, EventKind::Queued),
                (120, EventKind::Merged),
                (123, EventKind::LeftMerged),
            ],
        ),
    ];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 0);
}

#[test]
fn a_merge_with_no_merged_removal_skipped_the_queue() {
    let pulls = vec![
        pull(1, &[(60, EventKind::Queued), (120, EventKind::Removed)]),
        pull(2, &[(600, EventKind::Merged)]),
        pull(3, &[(700, EventKind::Merged)]),
    ];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 2);
    assert_eq!(day.queued, 1);
    assert_eq!(day.merged, 0);
}

#[test]
fn a_merged_removal_minutes_before_its_merge_still_vouches_for_it() {
    let pulls = vec![pull(
        1,
        &[
            (9 * 3600, EventKind::Queued),
            (10 * 3600, EventKind::LeftMerged),
            (10 * 3600 + 6 * 60, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 0);
}

#[test]
fn a_stay_ended_by_a_merge_without_a_removal_is_merged() {
    let pulls = vec![pull(
        1,
        &[(60, EventKind::Queued), (120, EventKind::Merged)],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.merged, 1);
    assert_eq!(day.still_queued, 0);
    assert_eq!(day.skipped, 0);
}

#[test]
fn a_merge_after_a_stay_that_ended_otherwise_skipped_the_queue() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Removed),
            (600, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 1);
}

#[test]
fn an_add_followed_by_another_add_before_any_end_is_removed_otherwise() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Queued),
            (180, EventKind::LeftMerged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.queued, 2);
    assert_eq!(day.removed, 1);
    assert_eq!(day.merged, 1);
}

#[test]
fn a_page_reads_each_pull_requests_base_and_whether_it_is_open() {
    let page = page();

    assert_eq!(page.pulls[0].base, "main");
    assert!(!page.pulls[0].open);
    assert!(page.pulls[2].open);
}

#[test]
fn a_merge_into_a_branch_the_queue_never_saw_did_not_skip_it() {
    let mut release = pull(2, &[(600, EventKind::Merged)]);
    release.base = "release/1.2".to_string();
    let pulls = vec![
        pull(1, &[(60, EventKind::Queued), (120, EventKind::LeftMerged)]),
        release,
    ];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 0);
}

#[test]
fn a_closed_pull_request_whose_add_has_no_end_was_removed_otherwise() {
    let pulls = vec![pull(1, &[(60, EventKind::Queued)])];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.removed, 1);
    assert_eq!(day.still_queued, 0);
}

#[test]
fn a_push_ends_a_stay_and_a_later_direct_merge_skipped_the_queue() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Pushed),
            (600, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.removed, 1);
    assert_eq!(day.skipped, 1);
}

#[test]
fn a_commit_made_in_the_queue_and_pushed_after_the_kick_leaves_the_kick_counted() {
    let value = serde_json::json!({"data": {"search": {"issueCount": 1,
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{"number": 7, "url": "https://github.com/acme/webapp/pull/7",
            "baseRefName": "main", "state": "MERGED", "timelineItems": {"nodes": [
                {"__typename": "AddedToMergeQueueEvent", "createdAt": "2027-01-15T10:00:00Z"},
                {"__typename": "PullRequestCommit", "commit": {"committedDate": "2027-01-15T10:05:00Z"}},
                {"__typename": "RemovedFromMergeQueueEvent", "createdAt": "2027-01-15T10:10:00Z",
                    "reason": "FAILED_CHECKS"},
                {"__typename": "HeadRefForcePushedEvent", "createdAt": "2027-01-15T10:15:00Z"},
                {"__typename": "AddedToMergeQueueEvent", "createdAt": "2027-01-15T10:20:00Z"},
                {"__typename": "MergedEvent", "createdAt": "2027-01-15T10:50:00Z"}]}}]}}});
    let pulls = parse_page(&value).unwrap().pulls;

    let day = totals(&pulls, utc(2027, 1, 15), utc(2027, 1, 16));

    assert_eq!(day.queued, 2);
    assert_eq!(day.kicked, 1);
    assert_eq!(day.merged, 1);
    assert_eq!(day.removed, 0);
    assert_eq!(day.skipped, 0);
    assert_eq!(day.unchanged, 0);
    assert_eq!(
        last_kick(&pulls, utc(2027, 1, 15), utc(2027, 1, 16)).map(|pull| pull.number),
        Some(7)
    );
}

#[test]
fn a_commit_with_no_queue_event_after_it_ends_its_stay_as_removed_otherwise() {
    let pulls = vec![open(pull(
        1,
        &[(60, EventKind::Queued), (120, EventKind::Committed)],
    ))];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.removed, 1);
    assert_eq!(day.still_queued, 0);
}

#[test]
fn a_commit_in_the_queue_then_a_direct_merge_ends_the_stay_and_skips_the_queue() {
    let pulls = vec![pull(
        1,
        &[
            (36_000, EventKind::Queued),
            (36_300, EventKind::Committed),
            (39_600, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.removed, 1);
    assert_eq!(day.merged, 0);
    assert_eq!(day.skipped, 1);
}

#[test]
fn commits_made_in_the_queue_before_a_kick_leave_the_stay_kicked() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Committed),
            (180, EventKind::Committed),
            (240, EventKind::Kicked),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.kicked, 1);
    assert_eq!(day.removed, 0);
}

#[test]
fn a_commit_made_in_a_kicked_stay_makes_the_later_merge_a_changed_one() {
    let pulls = vec![pull(
        1,
        &[
            (36_000, EventKind::Queued),
            (36_300, EventKind::Committed),
            (36_600, EventKind::Kicked),
            (37_200, EventKind::Queued),
            (39_000, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.kicked, 1);
    assert_eq!(day.merged, 1);
    assert_eq!(day.unchanged, 0);
}

#[test]
fn a_kick_then_a_merge_that_skipped_the_queue_is_not_merged_unchanged() {
    let pulls = vec![pull(
        1,
        &[
            (60, EventKind::Queued),
            (120, EventKind::Kicked),
            (600, EventKind::Merged),
        ],
    )];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.kicked, 1);
    assert_eq!(day.unchanged, 0);
}

#[test]
fn the_last_kick_of_a_span_is_the_latest_kicked_add_in_it() {
    let pulls = vec![
        pull(1, &[(3000, EventKind::Queued), (4000, EventKind::Kicked)]),
        pull(2, &[(100, EventKind::Queued), (200, EventKind::Kicked)]),
    ];

    let last = last_kick(&pulls, at(midnight()), at(midnight() + 3600)).unwrap();

    assert_eq!(last.number, 1);
}

#[test]
fn a_kick_whose_add_came_before_the_span_is_not_its_last_kick() {
    let pulls = vec![pull(
        1,
        &[(3000, EventKind::Queued), (4000, EventKind::Kicked)],
    )];

    assert!(last_kick(&pulls, at(midnight() + 3600), at(midnight() + 7200)).is_none());
}

#[test]
fn a_merge_before_the_first_add_the_reading_saw_is_not_counted() {
    let pulls = vec![
        pull(1, &[(60, EventKind::Merged)]),
        pull(2, &[(600, EventKind::Queued), (660, EventKind::Removed)]),
        pull(3, &[(700, EventKind::Merged)]),
    ];

    let day = totals(&pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.skipped, 1);
}

#[test]
fn a_percent_is_a_count_over_queued() {
    let page = page();

    let day = totals(&page.pulls, at(midnight()), at(midnight() + DAY));

    assert_eq!(day.percent(day.kicked), Some("42.9%".to_string()));
    assert_eq!(day.percent(1), Some("14.3%".to_string()));
}

#[test]
fn no_percent_without_a_pull_request_queued() {
    let page = page();

    let night = totals(
        &page.pulls,
        at(midnight() + 20 * 3600),
        at(midnight() + DAY),
    );

    assert_eq!(night.percent(0), None);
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

    assert_eq!(
        Period::Today.end(Period::Today.start(now, 0), 0),
        at(midnight() + DAY)
    );
    assert_eq!(
        Period::Week.end(Period::Week.start(now, 0), 0),
        at(midnight() + 3 * DAY)
    );
    assert_eq!(
        Period::Month.end(Period::Month.start(now, 0), 0),
        at(midnight() + 17 * DAY)
    );
}

#[test]
fn the_last_three_months_start_on_the_same_day_three_months_before_today() {
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 1, 15), 0),
        utc(2026, 10, 15)
    );
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 12, 13), 0),
        utc(2027, 9, 13)
    );
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 4, 1), 0),
        utc(2027, 1, 1)
    );
}

#[test]
fn the_last_three_months_start_on_the_last_day_of_a_shorter_month() {
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 5, 31), 0),
        utc(2027, 2, 28)
    );
    assert_eq!(
        Period::ThreeMonths.start(utc(2028, 5, 31), 0),
        utc(2028, 2, 29)
    );
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 7, 31), 0),
        utc(2027, 4, 30)
    );
}

#[test]
fn the_last_three_months_start_by_the_local_clock() {
    assert_eq!(
        Period::ThreeMonths.start(utc(2027, 5, 1), -5 * 3600),
        at(secs(2027, 1, 30) + 5 * 3600)
    );
}

#[test]
fn the_last_three_months_end_at_the_end_of_today() {
    let start = Period::ThreeMonths.start(utc(2027, 1, 15), 0);

    assert_eq!(Period::ThreeMonths.end(start, 0), utc(2027, 1, 16));
}

#[test]
fn the_last_three_months_end_after_the_last_day_of_a_month_longer_than_their_start() {
    let start = Period::ThreeMonths.start(utc(2027, 5, 31), 0);

    assert_eq!(Period::ThreeMonths.end(start, 0), utc(2027, 6, 1));
}

#[test]
fn the_last_three_months_in_a_leap_year_end_after_today() {
    let leap_day = Period::ThreeMonths.start(utc(2028, 5, 29), 0);
    let day_before = Period::ThreeMonths.start(utc(2028, 5, 28), 0);

    assert_eq!(leap_day, utc(2028, 2, 29));
    assert_eq!(Period::ThreeMonths.end(leap_day, 0), utc(2028, 6, 1));
    assert_eq!(Period::ThreeMonths.end(day_before, 0), utc(2028, 5, 29));
}

#[test]
fn this_year_runs_from_the_first_of_january_to_the_next() {
    assert_eq!(Period::Year.start(utc(2027, 5, 20), 0), utc(2027, 1, 1));
    assert_eq!(Period::Year.end(utc(2027, 1, 1), 0), utc(2028, 1, 1));
}

#[test]
fn last_year_is_the_whole_previous_calendar_year() {
    let start = Period::LastYear.start(utc(2027, 5, 20), 0);

    assert_eq!(start, utc(2026, 1, 1));
    assert_eq!(Period::LastYear.end(start, 0), utc(2027, 1, 1));
}

#[test]
fn a_leap_last_year_is_366_days_long() {
    let start = Period::LastYear.start(utc(2025, 3, 1), 0);

    assert_eq!(start, utc(2024, 1, 1));
    assert_eq!(
        Period::LastYear
            .end(start, 0)
            .duration_since(start)
            .unwrap(),
        Duration::from_secs(366 * DAY)
    );
}

#[test]
fn a_year_starts_by_the_local_clock() {
    assert_eq!(
        Period::Year.start(utc(2027, 1, 1), -5 * 3600),
        at(secs(2026, 1, 1) + 5 * 3600)
    );
    assert_eq!(
        Period::LastYear.start(utc(2027, 1, 1), -5 * 3600),
        at(secs(2025, 1, 1) + 5 * 3600)
    );
}

#[test]
fn only_last_year_is_closed() {
    assert!(Period::LastYear.closed());
    assert!(!Period::Year.closed());
    assert!(!Period::ThreeMonths.closed());
    assert!(!Period::Today.closed());
}

#[test]
fn the_periods_are_named_as_the_popup_reads_them() {
    assert_eq!(Period::Today.label(), "today");
    assert_eq!(Period::Week.label(), "this week");
    assert_eq!(Period::Month.label(), "this month");
    assert_eq!(Period::ThreeMonths.label(), "last 3 months");
    assert_eq!(Period::Year.label(), "this year");
    assert_eq!(Period::LastYear.label(), "last year");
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

fn secs(year: i32, month: u32, day: u32) -> u64 {
    let date = chrono::NaiveDate::from_ymd_opt(year, month, day).unwrap();
    u64::try_from(date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp()).unwrap()
}

fn utc(year: i32, month: u32, day: u32) -> SystemTime {
    at(secs(year, month, day))
}

fn pull(number: u64, events: &[(u64, EventKind)]) -> Pull {
    Pull {
        number,
        events: events
            .iter()
            .map(|(after, kind)| Event {
                at: at(midnight() + after),
                kind: *kind,
            })
            .collect(),
        ..Default::default()
    }
}

fn open(pull: Pull) -> Pull {
    Pull { open: true, ..pull }
}
