use crate::model::deployed::Comparison;
use crate::sources::failure::Failure;

use super::{App, Request};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompareAsk {
    pub repo: String,
    pub base: String,
    pub head: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compared {
    Asked,
    Answered(Comparison),
    Failed,
}

impl App {
    pub(super) fn ask_compares(&mut self) {
        let wanted: Vec<CompareAsk> = (0..self.deployed.tabs().len())
            .flat_map(|tab| self.compare_asks(tab))
            .collect();
        self.compares.retain(|ask, _| wanted.contains(ask));
        for ask in wanted {
            if !self.compares.contains_key(&ask) {
                self.compares.insert(ask.clone(), Compared::Asked);
                self.outbox.push(Request::Compare(ask));
            }
        }
    }

    pub(super) fn forget_failed_compares(&mut self, tab: usize) {
        let asks = self.compare_asks(tab);
        self.compares
            .retain(|ask, compared| *compared != Compared::Failed || !asks.contains(ask));
    }

    pub(super) fn receive_compare(&mut self, ask: CompareAsk, result: Result<Comparison, Failure>) {
        if let Some(compared) = self.compares.get_mut(&ask) {
            *compared = match result {
                Ok(comparison) => Compared::Answered(comparison),
                Err(_) => Compared::Failed,
            };
        }
    }

    fn compare_asks(&self, tab: usize) -> Vec<CompareAsk> {
        let context = self.context_in(tab);
        self.deployed
            .tabs()
            .get(tab)
            .map(|tab| {
                tab.column
                    .all()
                    .iter()
                    .filter_map(|row| context.compare_ask(row))
                    .collect()
            })
            .unwrap_or_default()
    }
}
