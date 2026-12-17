use conveyor::config::{Config, load};

#[test]
fn a_newrelic_account_and_cluster_load_and_conveyor_config_prints_them() {
    let config = loaded(
        "[newrelic]\naccount_id = 1234567\n[[repo]]\nname = \"acme/webapp\"\n[[repo.deploy]]\n[[repo.deploy.env]]\nname = \"prod\"\ndeployment = \"api\"\nnewrelic_cluster = \"acme-prod\"\n",
    );

    assert_eq!(config.newrelic.account_id, Some(1234567));
    assert_eq!(
        config.repo[0].deploy[0].env[0].newrelic_cluster.as_deref(),
        Some("acme-prod")
    );
    let printed = config.to_toml();
    assert!(
        printed.contains("[newrelic]\naccount_id = 1234567"),
        "{printed}"
    );
    assert!(
        printed.contains("newrelic_cluster = \"acme-prod\""),
        "{printed}"
    );
}

#[test]
fn a_config_without_newrelic_prints_none_of_it() {
    let printed = Config::default().to_toml();

    assert!(!printed.contains("newrelic"), "{printed}");
}

#[test]
fn an_unknown_key_under_newrelic_is_refused() {
    let refusal = refused("[newrelic]\naccount = 1\n");

    assert!(refusal.contains("unknown field `account`"), "{refusal}");
}

#[test]
fn a_blank_newrelic_cluster_is_refused_naming_the_environment() {
    let refusal = refused(&env("newrelic_cluster = \" \"\n"));

    assert!(
        refusal.ends_with(
            "[[repo.deploy.env]] \"prod\" of acme/webapp has a blank newrelic_cluster; remove it or name the cluster New Relic knows"
        ),
        "{refusal}"
    );
}

#[test]
fn a_newrelic_cluster_with_spaces_around_it_is_refused() {
    let refusal = refused(&env("newrelic_cluster = \"acme-prod \"\n"));

    assert!(
        refusal.ends_with(
            "[[repo.deploy.env]] \"prod\" of acme/webapp has spaces around its newrelic_cluster; write it as \"acme-prod\""
        ),
        "{refusal}"
    );
}

fn env(extra: &str) -> String {
    format!(
        "[[repo]]\nname = \"acme/webapp\"\n[[repo.deploy]]\n[[repo.deploy.env]]\nname = \"prod\"\ndeployment = \"api\"\n{extra}"
    )
}

fn loaded(text: &str) -> Config {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    load(&path).unwrap()
}

fn refused(text: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    load(&path).unwrap_err().to_string()
}
