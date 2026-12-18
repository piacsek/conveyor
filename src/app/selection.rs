use super::{App, Listing, Row, Stage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Selection {
    anchor: u64,
    keys: Vec<u64>,
}

impl App {
    pub(super) fn extend_selection(&mut self, step: impl Fn(&mut dyn Listing)) {
        if self.focus != Stage::Prs {
            return;
        }
        let Some(cursor) = self.selected_key() else {
            return;
        };
        let visible = self.visible_pulls();
        let anchor = self
            .selection
            .as_ref()
            .map(|selection| selection.anchor)
            .filter(|anchor| visible.contains(anchor))
            .unwrap_or(cursor);
        self.prs.keep_cursor_when_a_page_lands();
        self.with_focused(step);
        let visible = self.visible_pulls();
        let at = |key: u64| visible.iter().position(|other| *other == key);
        let (Some(from), Some(to)) = (at(anchor), self.selected_key().and_then(at)) else {
            return;
        };
        let keys = visible[from.min(to)..=from.max(to)].to_vec();
        self.selection = Some(Selection { anchor, keys });
    }

    pub fn selected_pulls(&self) -> Vec<u64> {
        let Some(selection) = &self.selection else {
            return Vec::new();
        };
        self.visible_pulls()
            .into_iter()
            .filter(|key| selection.keys.contains(key))
            .collect()
    }

    pub(super) fn clear_a_selection_with_a_gap(&mut self) {
        let selected = self.selected_pulls();
        let visible = self.visible_pulls();
        let at = |key: &u64| visible.iter().position(|other| other == key);
        let (Some(first), Some(last)) =
            (selected.first().and_then(at), selected.last().and_then(at))
        else {
            return;
        };
        if last - first + 1 != selected.len() {
            self.clear_selection();
        }
    }

    pub(super) fn clear_selection(&mut self) -> bool {
        self.selection.take().is_some()
    }

    fn visible_pulls(&self) -> Vec<u64> {
        self.prs
            .column()
            .visible()
            .iter()
            .map(|pr| pr.key())
            .collect()
    }
}
