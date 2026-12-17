use std::io;

use conveyor::app::{Input, Request, Stage};
use conveyor::config::{Config, Deploy, DeployEnv, Newrelic, Repo};
use conveyor::model::builds::BuildStatus;
use conveyor::model::deployed::Deployment;
use conveyor::sources::failure::Failure;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::{line_after, tall};
use crate::support::{
    Harness, behind_by, build, builds, compared, deployed, deployed_in, deployment, key,
    sync_target,
};

#[test]
fn s_on_an_environment_behind_main_with_an_argocd_app_offers_to_sync_it() {
    let mut h = tall();

    h.run(on_deployed(vec![key(KeyCode::Char('S'))])).unwrap();

    let screen = h.screen();
    assert!(screen.contains("Manage uat"), "{screen}");
    assert!(screen.contains("u  sync"), "{screen}");
    assert!(!screen.contains("u  sync ·"), "{screen}");
}

#[test]
fn an_environment_without_an_argocd_app_is_never_synced() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("u  sync · no argocd_app for prod"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_sync), "{:?}", h.requests);
}

#[test]
fn an_environment_at_main_is_up_to_date() {
    let mut h = tall();
    let mut uat = with_app(deployment("uat", 30, None), "acme-uat");
    uat.sha = Some(format!("{:040x}", 30));

    h.run(focused(vec![
        builds(main_builds()),
        deployed(vec![uat]),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("u  sync · uat is up to date with main"),
        "{}",
        h.screen()
    );
}

#[test]
fn an_environment_older_than_the_loaded_builds_cannot_say_how_far_behind_it_is() {
    let mut h = tall();

    h.run(focused(vec![
        builds(main_builds()),
        deployed(vec![with_app(deployment("uat", 7, None), "acme-uat")]),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(
        h.screen()
            .contains("u  sync · can't tell how far uat is behind main"),
        "{}",
        h.screen()
    );
}

#[test]
fn an_environment_github_counts_behind_main_is_offered_with_that_count() {
    let mut h = tall();

    h.run(focused(vec![
        builds(main_builds()),
        deployed(vec![with_app(deployment("uat", 7, None), "acme-uat")]),
        compared(7, 28, Ok(behind_by(50, 3 * 86_400))),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("sync acme-uat (uat, ↓52 behind main)?"),
        "{}",
        h.screen()
    );
}

#[test]
fn u_asks_before_it_syncs() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("sync acme-uat (uat, ↓2 behind main)?"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_sync), "{:?}", h.requests);
}

#[test]
fn y_sends_the_sync_and_the_card_says_it_is_syncing() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
    ]))
    .unwrap();

    assert!(
        h.requests
            .contains(&Request::Sync(sync_target("uat", "acme-uat", 2))),
        "{:?}",
        h.requests
    );
    assert!(h.screen().contains("syncing acme-uat…"), "{}", h.screen());
}

#[test]
fn the_card_says_syncing_while_the_sync_runs() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        key(KeyCode::Char('j')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(line_after(&screen, "uat").contains("syncing…"), "{screen}");
}

#[test]
fn any_other_key_cancels_the_sync() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('n')),
    ]))
    .unwrap();

    assert!(h.screen().contains("sync cancelled"), "{}", h.screen());
    assert!(!h.requests.iter().any(is_sync), "{:?}", h.requests);
}

#[test]
fn y_after_a_refresh_caught_the_environment_up_sends_nothing() {
    let mut h = tall();
    let mut caught_up = with_app(deployment("uat", 30, None), "acme-uat");
    caught_up.sha = Some(format!("{:040x}", 30));

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        deployed(vec![caught_up]),
        key(KeyCode::Char('y')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("uat is up to date with main"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_sync), "{:?}", h.requests);
}

#[test]
fn s_is_refused_while_the_sync_runs() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(!h.screen().contains("Manage uat"), "{}", h.screen());
    assert!(h.screen().contains("syncing acme-uat…"), "{}", h.screen());
}

#[test]
fn while_the_sync_runs_s_still_offers_the_memory_chart_and_g_opens_it() {
    let config = Config {
        newrelic: Newrelic {
            account_id: Some(7),
        },
        ..Config::default()
    };
    let mut h = Harness::with_config(160, 20, config);
    let mut uat = with_app(deployment("uat", 28, None), "acme-uat");
    uat.newrelic_cluster = Some("acme-staging".to_string());
    uat.namespace = "web".to_string();

    h.run(focused(vec![
        builds(main_builds()),
        deployed(vec![uat]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('g')),
    ]))
    .unwrap();

    assert!(h.screen().contains("memory · uat"), "{}", h.screen());
    assert!(
        h.requests
            .iter()
            .any(|request| matches!(request, Request::Memory(_))),
        "{:?}",
        h.requests
    );
}

#[test]
fn a_sync_that_started_says_so_and_refreshes_its_tab() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        synced(Ok(())),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("sync of acme-uat started"),
        "{}",
        h.screen()
    );
    assert_eq!(
        h.requests.last(),
        Some(&Request::Refresh(Stage::Deployed, 0))
    );
}

#[test]
fn a_failed_sync_marks_the_card_and_esc_clears_it() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        synced(Err("can't reach ArgoCD: connect to the VPN and retry")),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        line_after(&screen, "uat").contains("! sync failed: can't reach ArgoCD"),
        "{screen}"
    );
    assert!(
        screen.contains("can't reach ArgoCD: connect to the VPN and retry"),
        "{screen}"
    );
    h.run(vec![key(KeyCode::Esc)]).unwrap();
    assert!(!h.screen().contains("! sync failed"), "{}", h.screen());
}

#[test]
fn a_sync_with_no_answer_may_have_started_and_refreshes_its_tab() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        Ok(Input::Synced(
            sync_target("uat", "acme-uat", 2),
            Err(no_answer()),
        )),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(
        line_after(&screen, "uat").contains("! may be syncing"),
        "{screen}"
    );
    assert!(!screen.contains("sync failed"), "{screen}");
    assert!(
        screen.contains(
            "can't reach ArgoCD: connect to the VPN and retry; the sync may have started"
        ),
        "{screen}"
    );
    assert_eq!(
        h.requests.last(),
        Some(&Request::Refresh(Stage::Deployed, 0))
    );
    h.run(vec![key(KeyCode::Char('d'))]).unwrap();
    assert!(
        h.screen()
            .contains("sync: may be syncing; argocd did not answer within 30s"),
        "{}",
        h.screen()
    );
}

#[test]
fn a_sync_argocd_refused_sends_no_refresh() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        synced(Err(
            "ArgoCD refused the sync of acme-uat: ask for sync access",
        )),
    ]))
    .unwrap();

    assert!(
        !h.requests.contains(&Request::Refresh(Stage::Deployed, 0)),
        "{:?}",
        h.requests
    );
}

#[test]
fn an_environment_whose_last_read_failed_is_not_synced() {
    let mut h = tall();
    let mut uat = with_app(deployment("uat", 28, None), "acme-uat");
    uat.error = Some("ERROR: Active profile expired.".to_string().into());

    h.run(focused(vec![
        builds(main_builds()),
        deployed(vec![uat]),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("u  sync · can't read uat; press r"),
        "{}",
        h.screen()
    );
}

#[test]
fn y_after_main_moved_says_so() {
    let mut h = tall();
    let mut moved = vec![build(31, BuildStatus::Success, None)];
    moved.extend(main_builds());

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        builds(moved),
        key(KeyCode::Char('y')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("main moved; press S again"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.iter().any(is_sync), "{:?}", h.requests);
}

#[test]
fn a_sync_in_one_deploy_leaves_the_same_environment_of_another_deploy_free() {
    let mut h = Harness::with_config(160, 20, two_deploys());

    h.run(focused(vec![
        builds(main_builds()),
        deployed_in(0, "api", vec![uat("api")]),
        deployed_in(1, "worker", vec![uat("worker")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        key(KeyCode::Tab),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(h.requests.iter().any(is_sync), "{:?}", h.requests);
    assert!(h.screen().contains("Manage uat"), "{}", h.screen());
}

#[test]
fn a_sync_answered_after_a_tab_switch_refreshes_the_tab_it_was_sent_from_once() {
    let mut h = Harness::with_config(160, 20, two_deploys());

    h.run(focused(vec![
        builds(main_builds()),
        deployed_in(0, "api", vec![uat("api")]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('u')),
        key(KeyCode::Char('y')),
        key(KeyCode::Tab),
        Ok(Input::Synced(
            {
                let mut target = sync_target("uat", "acme-uat", 2);
                target.target = "ctx / api / api".to_string();
                target
            },
            Ok(()),
        )),
    ]))
    .unwrap();

    assert_eq!(
        h.requests.last(),
        Some(&Request::RefreshOnce(Stage::Deployed, 0))
    );
}

fn on_deployed(then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = focused(vec![
        builds(main_builds()),
        deployed(vec![
            with_app(deployment("uat", 28, None), "acme-uat"),
            deployment("prod", 29, None),
        ]),
    ]);
    inputs.extend(then);
    inputs
}

fn focused(then: Vec<io::Result<Input>>) -> Vec<io::Result<Input>> {
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
    ];
    inputs.extend(then);
    inputs
}

fn main_builds() -> Vec<conveyor::model::builds::Build> {
    vec![
        build(30, BuildStatus::Success, None),
        build(29, BuildStatus::Success, None),
        build(28, BuildStatus::Success, None),
    ]
}

fn with_app(mut row: Deployment, app: &str) -> Deployment {
    row.argocd_app = Some(app.to_string());
    row
}

fn uat(deployment: &str) -> Deployment {
    let mut row = with_app(crate::support::deployment("uat", 28, None), "acme-uat");
    row.target = format!("ctx / {deployment} / {deployment}");
    row
}

fn two_deploys() -> Config {
    let system = |name: &str| Deploy {
        system: name.to_string(),
        env: vec![DeployEnv {
            name: "uat".to_string(),
            deployment: name.to_string(),
            ..DeployEnv::default()
        }],
        ..Deploy::default()
    };
    Config {
        repo: vec![Repo {
            name: "acme/webapp".to_string(),
            deploy: vec![system("api"), system("worker")],
            ..Repo::default()
        }],
        ..Config::default()
    }
}

fn synced(result: Result<(), &str>) -> io::Result<Input> {
    Ok(Input::Synced(
        sync_target("uat", "acme-uat", 2),
        result.map_err(|err| Failure::from(err.to_string())),
    ))
}

fn no_answer() -> Failure {
    Failure::unanswered_by(
        "argocd",
        "may be syncing",
        30,
        "can't reach ArgoCD: connect to the VPN and retry; the sync may have started".to_string(),
    )
}

fn is_sync(request: &Request) -> bool {
    matches!(request, Request::Sync(_))
}
