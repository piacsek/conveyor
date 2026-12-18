use conveyor::config::{Config, Prs};
use conveyor::sources::demo::{self, Demo};
use conveyor::sources::fetch::fetch_prs;

#[test]
fn the_demo_has_its_own_my_prs_tabs() {
    let user = Config {
        prs: Prs {
            limit: 3,
            ..Default::default()
        },
        ..Default::default()
    };

    let config = demo::config(user);

    assert_eq!(config.prs.tab.len(), 2);
    assert_eq!(config.prs.tab[0].name, "mine");
    assert_eq!(config.prs.tab[1].name, "review");
}

#[test]
fn the_demo_review_tab_holds_other_pull_requests_than_mine() {
    let config = demo::config(Config::default());

    let review = fetch_prs(&Demo, &config, 1, 1).unwrap().prs;

    assert_eq!(review.len(), 2);
    assert_eq!(review[0].number, 4844);
    assert_eq!(review[1].number, 212);
    assert_eq!(review[1].repo, "acme/infra");
}

#[test]
fn the_demo_keeps_the_users_page_size() {
    let config = demo::config(limited(2));

    assert_eq!(config.prs.limit, 2);
    assert_eq!(config.prs.tab.len(), 2);
}

#[test]
fn the_demo_counts_every_pull_request_of_the_mine_tab() {
    let config = demo::config(Config::default());

    let mine = fetch_prs(&Demo, &config, 0, 1).unwrap();

    assert_eq!(mine.total, 6);
    assert_eq!(mine.prs.len(), 6);
    assert!(!mine.more);
}

#[test]
fn the_demo_answers_one_page_of_the_page_size() {
    let config = demo::config(limited(2));

    let mine = fetch_prs(&Demo, &config, 0, 1).unwrap();

    assert_eq!(mine.prs.len(), 2);
    assert_eq!(mine.total, 6);
    assert!(mine.more);
}

#[test]
fn the_demo_pages_follow_one_another_to_the_last() {
    let config = demo::config(limited(2));
    let first = fetch_prs(&Demo, &config, 0, 1).unwrap();

    let all = fetch_prs(&Demo, &config, 0, 3).unwrap();

    assert_eq!(all.prs.len(), 6);
    assert_eq!(all.prs[0].number, first.prs[0].number);
    assert_eq!(all.prs[2].number, 4830);
    assert!(!all.more);
}

#[test]
fn a_demo_pull_request_of_mine_is_stacked_on_another_one_of_mine() {
    let config = demo::config(Config::default());

    let mine = fetch_prs(&Demo, &config, 0, 1).unwrap().prs;

    let child = mine
        .iter()
        .find(|pr| pr.number == 4821 && pr.repo == "acme/webapp")
        .unwrap();
    let parent = mine
        .iter()
        .find(|pr| pr.repo == child.repo && pr.head_ref == child.base_ref);
    assert_eq!(parent.map(|pr| pr.number), Some(4825));
}

#[test]
fn the_approved_demo_pull_request_names_two_approvers() {
    let config = demo::config(Config::default());

    let mine = fetch_prs(&Demo, &config, 0, 1).unwrap().prs;

    let approved = mine
        .iter()
        .find(|pr| pr.number == 4821 && pr.repo == "acme/webapp")
        .unwrap();
    assert_eq!(approved.approvers, ["alice", "bob"]);
}

fn limited(limit: usize) -> Config {
    Config {
        prs: Prs {
            limit,
            ..Default::default()
        },
        ..Default::default()
    }
}
