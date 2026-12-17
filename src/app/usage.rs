use crate::model::usage::PodUsage;
use crate::sources::failure::Failure;

use super::actions::memory_target;
use super::{App, MemoryTarget, Stage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageAsk {
    pub target: MemoryTarget,
    pub serial: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageView {
    pub target: MemoryTarget,
    pub serial: u64,
    pub in_flight: bool,
    pub due: bool,
    pub read: Option<Result<Vec<PodUsage>, Failure>>,
}

impl App {
    pub fn usage_needed(&mut self) -> Option<UsageAsk> {
        let wanted = self.usage_target();
        if self.usage.as_ref().map(|view| &view.target) != wanted.as_ref() {
            self.usage = wanted.map(|target| UsageView {
                target,
                serial: 0,
                in_flight: false,
                due: true,
                read: None,
            });
            self.mark_usage_latest(None);
        }
        let view = self.usage.as_mut()?;
        if !view.due || view.in_flight {
            return None;
        }
        self.usage_serial += 1;
        view.serial = self.usage_serial;
        view.in_flight = true;
        view.due = false;
        let ask = UsageAsk {
            target: view.target.clone(),
            serial: view.serial,
        };
        self.mark_usage_latest(Some(ask.serial));
        Some(ask)
    }

    pub fn receive_usage(&mut self, ask: UsageAsk, result: Result<Vec<PodUsage>, Failure>) {
        let Some(view) = self.usage.as_mut().filter(|view| view.serial == ask.serial) else {
            return;
        };
        view.in_flight = false;
        view.read = Some(result);
    }

    pub(super) fn usage_refreshed(&mut self) {
        if let Some(view) = self.usage.as_mut().filter(|view| !view.in_flight) {
            view.due = true;
        }
    }

    pub fn pod_usage(&self) -> &[PodUsage] {
        match self.usage.as_ref().and_then(|view| view.read.as_ref()) {
            Some(Ok(pods)) => pods,
            _ => &[],
        }
    }

    fn usage_target(&self) -> Option<MemoryTarget> {
        if !self.details || self.focus != Stage::Deployed {
            return None;
        }
        let tab = self.deployed.active();
        let row = tab.column.selected()?;
        memory_target(row, tab.system.as_deref().unwrap_or_default(), &self.config).ok()
    }

    fn mark_usage_latest(&self, serial: Option<u64>) {
        if let Ok(mut latest) = self.usage_latest.lock() {
            *latest = serial;
        }
    }
}
