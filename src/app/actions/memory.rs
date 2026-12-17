use crate::app::Context;
use crate::config::Config;
use crate::model::deployed::Deployment;

use super::{Choice, Offer, offer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryTarget {
    pub env: String,
    pub system: String,
    pub target: String,
    pub account_id: u64,
    pub cluster: String,
    pub namespace: String,
    pub deployment: String,
}

pub(in crate::app) fn memory_offer(row: &Deployment, system: &str, context: &Context) -> Offer {
    offer(
        'g',
        "memory",
        memory_target(row, system, context.config).map(Choice::Memory),
    )
}

pub(in crate::app) fn memory_target(
    row: &Deployment,
    system: &str,
    config: &Config,
) -> Result<MemoryTarget, String> {
    match (config.newrelic.account_id, &row.newrelic_cluster) {
        (None, _) => Err("no [newrelic] account_id".to_string()),
        (Some(_), None) => Err(format!("no newrelic_cluster for {}", row.env)),
        (Some(_), Some(_)) if row.namespace.is_empty() => {
            Err(format!("no namespace for {}", row.env))
        }
        (Some(account_id), Some(cluster)) => Ok(MemoryTarget {
            env: row.env.clone(),
            system: system.to_string(),
            target: row.target.clone(),
            account_id,
            cluster: cluster.clone(),
            namespace: row.namespace.clone(),
            deployment: row.deployment.clone(),
        }),
    }
}
