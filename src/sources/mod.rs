pub mod argocd;
pub mod demo;
pub mod failure;
pub mod fetch;
pub mod github;
pub mod health;
pub mod health_cache;
pub mod kube;
pub mod newrelic;
mod runner;

use std::sync::{Mutex, MutexGuard};

static SPAWNING: Mutex<()> = Mutex::new(());

pub(crate) fn spawning() -> MutexGuard<'static, ()> {
    SPAWNING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
