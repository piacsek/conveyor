use conveyor::app::{Handoff, Request, Stage, TshTarget};
use conveyor::model::kubeconfig::Teleport;
use ratatui::crossterm::event::KeyCode;

use crate::helpers::tall;
use crate::support::{deployed, deployment, key};

#[test]
fn a_card_on_a_teleport_context_that_is_not_logged_out_draws_no_login_hint() {
    let mut h = tall();
    let mut fine = environment("staging", "uat");
    fine.error = None;
    let mut missing = environment("prod", "qa");
    missing.sha = None;
    missing.error = Some(
        "Error from server (NotFound): deployments.apps \"api\" not found"
            .to_string()
            .into(),
    );

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![fine, missing]),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('d')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("deployments.apps"), "{screen}");
    assert!(!screen.contains("logged out?"), "{screen}");
}

#[test]
fn s_on_an_environment_on_a_teleport_context_offers_to_log_in_again() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Manage prod"), "{screen}");
    assert!(screen.contains("l  log in to Teleport"), "{screen}");
    assert!(!screen.contains("not a Teleport context"), "{screen}");
}

#[test]
fn l_on_an_environment_off_teleport_is_dim_and_runs_nothing() {
    let mut h = tall();
    let mut row = deployment("dev", 2, None);
    row.context = "acme-dev".to_string();

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![row]),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('l')),
    ])
    .unwrap();

    assert!(h.opener.handoffs().is_empty());
    assert!(
        h.screen()
            .contains("l  log in to Teleport · not a Teleport context"),
        "{}",
        h.screen()
    );
}

#[test]
fn l_in_the_popup_hands_the_cluster_to_tsh_and_refreshes_deployed() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('l')),
    ]))
    .unwrap();

    let handoffs = h.opener.handoffs();
    assert_eq!(handoffs.len(), 1);
    assert_eq!(
        handoffs[0],
        Handoff::TshLogin(TshTarget {
            env: "prod".to_string(),
            teleport: Teleport {
                kube_cluster: "qa".to_string(),
                tsh: "tsh".to_string(),
                ..Default::default()
            },
        })
    );
    assert_eq!(
        h.requests.last(),
        Some(&Request::Refresh(Stage::Deployed, 0))
    );
    assert!(!h.screen().contains("Manage prod"), "{}", h.screen());
}

#[test]
fn the_deployed_reads_wait_while_tsh_has_the_terminal_and_go_on_after() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('k')),
        Ok(conveyor::app::Input::Resumed),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('l')),
    ]))
    .unwrap();

    let held = h.opener.held_during_handoffs();
    assert_eq!(held.len(), 2);
    assert!(!held[0]);
    assert!(held[1]);
    assert!(!conveyor::sources::kube::held());
}

#[test]
fn a_tsh_that_never_left_the_terminal_says_why_and_refreshes_nothing() {
    let mut h = tall();
    h.opener.keep_the_terminal();
    h.opener.fail_next("demo: tsh is not run");

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('l')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("demo: tsh is not run"),
        "{}",
        h.screen()
    );
    assert!(!h.requests.contains(&Request::Refresh(Stage::Deployed, 0)));
}

fn on_deployed(
    then: Vec<std::io::Result<conveyor::app::Input>>,
) -> Vec<std::io::Result<conveyor::app::Input>> {
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![
            environment("staging", "uat"),
            environment("prod", "qa"),
        ]),
    ];
    inputs.extend(then);
    inputs
}

fn environment(name: &str, cluster: &str) -> conveyor::model::deployed::Deployment {
    let mut row = deployment(name, 2, None);
    row.context = format!("teleport.acme.example-{cluster}");
    row.namespace = "web".to_string();
    row.teleport = Some(Teleport {
        kube_cluster: cluster.to_string(),
        tsh: "tsh".to_string(),
        ..Default::default()
    });
    row
}
