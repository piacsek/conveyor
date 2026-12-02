use conveyor::app::{K9sTarget, Stage};
use ratatui::crossterm::event::KeyCode;

use crate::helpers::tall;
use crate::support::{deployed, deployment, failed, key};

#[test]
fn s_on_an_environment_offers_to_open_it_in_k9s() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("Manage prod"), "{screen}");
    assert!(screen.contains("k  open in k9s"), "{screen}");
}

#[test]
fn s_on_an_environment_whose_kubectl_failed_still_offers_k9s() {
    let mut h = tall();
    let mut prod = deployment("prod", 2, None);
    prod.error = Some("ERROR: Active profile expired.".to_string().into());

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![prod]),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    let screen = h.screen();
    assert!(screen.contains("k  open in k9s"), "{screen}");
}

#[test]
fn s_in_deployed_with_no_environment_says_nothing_is_selected() {
    let mut h = tall();

    h.run(vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('S')),
    ])
    .unwrap();

    assert!(h.screen().contains("nothing selected"), "{}", h.screen());
}

#[test]
fn s_refuses_while_the_last_refresh_of_deployed_failed() {
    let mut h = tall();

    h.run(on_deployed(vec![
        failed(Stage::Deployed, "kubectl: no answer"),
        key(KeyCode::Char('S')),
    ]))
    .unwrap();

    assert!(
        h.screen()
            .contains("the last refresh failed; press r and try again"),
        "{}",
        h.screen()
    );
}

#[test]
fn k_in_the_popup_hands_the_environment_to_k9s() {
    let mut h = tall();

    h.run(on_deployed(vec![
        key(KeyCode::Char('j')),
        key(KeyCode::Char('S')),
        key(KeyCode::Char('k')),
    ]))
    .unwrap();

    assert_eq!(
        h.opener.k9s_targets(),
        vec![K9sTarget {
            context: "ctx-prod".to_string(),
            namespace: "web".to_string(),
        }]
    );
    assert!(!h.screen().contains("Manage prod"), "{}", h.screen());
}

#[test]
fn a_k9s_that_could_not_run_says_why_in_the_footer() {
    let mut h = tall();
    h.opener.fail_next("k9s not found on PATH");

    h.run(on_deployed(vec![
        key(KeyCode::Char('S')),
        key(KeyCode::Char('k')),
    ]))
    .unwrap();

    assert!(
        h.screen().contains("k9s not found on PATH"),
        "{}",
        h.screen()
    );
}

fn on_deployed(
    then: Vec<std::io::Result<conveyor::app::Input>>,
) -> Vec<std::io::Result<conveyor::app::Input>> {
    let mut inputs = vec![
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('l')),
        deployed(vec![
            environment("staging", "ctx-staging"),
            environment("prod", "ctx-prod"),
        ]),
    ];
    inputs.extend(then);
    inputs
}

fn environment(name: &str, context: &str) -> conveyor::model::deployed::Deployment {
    let mut row = deployment(name, 2, None);
    row.context = context.to_string();
    row.namespace = "web".to_string();
    row
}
