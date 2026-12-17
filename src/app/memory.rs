use std::time::{Duration, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::model::memory::{PodMemory, Resource};
use crate::sources::failure::Failure;

use super::{Action, App, MemoryTarget, Mode};

pub const MEMORY_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryAsk {
    pub target: MemoryTarget,
    pub resource: Resource,
    pub serial: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRead {
    pub pods: Vec<PodMemory>,
    pub at: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryView {
    pub target: MemoryTarget,
    pub resource: Resource,
    pub serial: u64,
    pub settled_at: SystemTime,
    pub in_flight: bool,
    pub read: Option<Result<MemoryRead, Failure>>,
    pub timeline: bool,
}

impl App {
    pub(super) fn open_memory(&mut self, target: MemoryTarget) -> Action {
        self.mode = Mode::Memory(MemoryView {
            target,
            resource: Resource::Memory,
            serial: 0,
            settled_at: self.now,
            in_flight: false,
            read: None,
            timeline: false,
        });
        self.ask_memory().map_or(Action::Continue, Action::Memory)
    }

    fn ask_memory(&mut self) -> Option<MemoryAsk> {
        let Mode::Memory(view) = &mut self.mode else {
            return None;
        };
        if view.in_flight {
            return None;
        }
        self.memory_serial += 1;
        view.serial = self.memory_serial;
        view.in_flight = true;
        let ask = MemoryAsk {
            target: view.target.clone(),
            resource: view.resource,
            serial: view.serial,
        };
        self.mark_memory_latest(Some(ask.serial));
        Some(ask)
    }

    pub fn receive_memory(&mut self, ask: MemoryAsk, result: Result<Vec<PodMemory>, Failure>) {
        let Mode::Memory(view) = &mut self.mode else {
            return;
        };
        if view.serial != ask.serial {
            return;
        }
        view.in_flight = false;
        view.settled_at = self.now;
        view.read = Some(result.map(|pods| MemoryRead { pods, at: self.now }));
    }

    pub fn memory_due(&mut self) -> Option<MemoryAsk> {
        let Mode::Memory(view) = &self.mode else {
            return None;
        };
        let due = self
            .now
            .duration_since(view.settled_at)
            .is_ok_and(|since| since >= MEMORY_EVERY);
        if due { self.ask_memory() } else { None }
    }

    pub(super) fn memory_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = Mode::Normal;
                self.mark_memory_latest(None);
            }
            KeyCode::Char('r') => {
                return self.ask_memory().map_or(Action::Continue, Action::Memory);
            }
            KeyCode::Char('h') => return self.show_resource(Resource::previous),
            KeyCode::Char('l') => return self.show_resource(Resource::next),
            KeyCode::Char('d') => {
                if let Mode::Memory(view) = &mut self.mode {
                    view.timeline = !view.timeline;
                }
            }
            _ => {}
        }
        Action::Continue
    }

    fn show_resource(&mut self, step: fn(Resource) -> Option<Resource>) -> Action {
        let Mode::Memory(view) = &mut self.mode else {
            return Action::Continue;
        };
        let Some(resource) = step(view.resource) else {
            return Action::Continue;
        };
        view.resource = resource;
        view.read = None;
        view.in_flight = false;
        self.ask_memory().map_or(Action::Continue, Action::Memory)
    }

    fn mark_memory_latest(&self, serial: Option<u64>) {
        if let Ok(mut latest) = self.memory_latest.lock() {
            *latest = serial;
        }
    }
}
