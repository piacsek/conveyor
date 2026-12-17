use crate::model::deployed::Deployment;
use crate::model::usage::ReplicaSetUsage;
use crate::sources::failure::Failure;

use super::actions::memory_target;
use super::column::{Row, deployment_key};
use super::{App, MemoryTarget};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotAsk {
    pub tab: usize,
    pub target: MemoryTarget,
}

impl App {
    pub(super) fn hot_needed(&mut self, tab: usize) -> Vec<HotAsk> {
        let Some(shown) = self.deployed.tabs().get(tab) else {
            return Vec::new();
        };
        let system = shown.system.as_deref().unwrap_or_default();
        let asks: Vec<HotAsk> = shown
            .column
            .all()
            .iter()
            .filter(|row| !self.hot_asked.contains(&(tab, row.key())))
            .filter_map(|row| memory_target(row, system, &self.config).ok())
            .map(|target| HotAsk { tab, target })
            .collect();
        self.hot_asked.extend(asks.iter().map(hot_key));
        asks
    }

    pub fn receive_hot(&mut self, ask: HotAsk, result: Result<Vec<ReplicaSetUsage>, Failure>) {
        let key = hot_key(&ask);
        if !self.hot_asked.remove(&key) {
            return;
        }
        match result {
            Ok(sets) => {
                self.hot.insert(key, sets);
            }
            Err(_) => {
                self.hot.remove(&key);
            }
        }
    }

    pub(super) fn hot_failed(&mut self, tab: usize) {
        self.hot.retain(|(shown, _), _| *shown != tab);
        self.hot_asked.retain(|(shown, _)| *shown != tab);
    }

    pub fn hot_on(&self, tab: usize, row: &Deployment) -> Option<&ReplicaSetUsage> {
        let current = row.replica_set()?;
        self.hot
            .get(&(tab, row.key()))?
            .iter()
            .find(|set| set.replicaset == current)
    }
}

fn hot_key(ask: &HotAsk) -> (usize, u64) {
    (ask.tab, deployment_key(&ask.target.env, &ask.target.target))
}
