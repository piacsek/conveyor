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

fn environment(name: &str, cluster: &str) -> conveyor::model::deployed::Deployment {
    let mut row = deployment(name, 2, None);
    row.context = format!("teleport.acme.example-{cluster}");
    row.namespace = "web".to_string();
    row.teleport_cluster = Some(cluster.to_string());
    row
}
