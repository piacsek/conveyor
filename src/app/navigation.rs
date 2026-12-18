use std::time::SystemTime;

use super::{Action, App, Listing, Mode, Request, Stage};
use crate::text;

impl App {
    pub fn filter(&self) -> Option<&str> {
        self.query.as_deref()
    }

    pub fn editing_filter(&self) -> bool {
        matches!(self.mode, Mode::Filter(_))
    }

    pub fn focused_error(&self) -> Option<&str> {
        self.stage(self.focus).error()
    }

    pub fn focused_fetched_at(&self) -> Option<SystemTime> {
        self.stage(self.focus).listing().fetched_at()
    }

    pub fn focused_counts(&self) -> (usize, usize) {
        self.stage(self.focus).listing().counts()
    }

    pub(super) fn switch_tab(&mut self, pick: impl Fn(usize, usize) -> usize) -> Action {
        let stage = self.stage(self.focus);
        let count = stage.tab_names().len();
        let active = stage.active_tab();
        if count < 2 {
            return Action::Continue;
        }
        let tab = pick(active, count);
        if tab >= count || tab == active {
            return Action::Continue;
        }
        self.clear_selection();
        for stage in self.focus.tab_group() {
            self.stage_mut(*stage).select_tab(tab);
        }
        self.query = None;
        for stage in Stage::ALL {
            self.stage_mut(stage).listing_mut().clear_filter();
        }
        self.reset_scroll();
        Action::RefreshEach(self.focus.tab_group())
    }

    pub fn refresh_request(&self, stage: Stage) -> Request {
        Request::Refresh(stage, self.stage(stage).active_tab())
    }

    pub(super) fn refocus(&mut self, step: impl Fn(Stage) -> Stage) {
        self.clear_selection();
        self.focus = step(self.focus);
        self.reset_scroll();
    }

    /// Both panes start at their resting place: the details at the top, the log at its end.
    pub(super) fn reset_scroll(&mut self) {
        self.details_scroll = 0;
        self.log_scroll = u16::MAX;
    }

    /// `Ctrl-d`/`Ctrl-u` move the log pane while it is open, else the details pane.
    pub(super) fn scroll_details(&mut self, half_pages: i32) {
        let (scroll, page) = if self.details && self.selected_log().is_some() {
            (&mut self.log_scroll, self.log_page)
        } else {
            (&mut self.details_scroll, self.details_page)
        };
        let step = i32::from((page / 2).max(1));
        let next = i32::from(*scroll) + half_pages * step;
        *scroll = text::scroll(next);
    }

    pub(super) fn half_changelog(&self) -> i32 {
        i32::from((self.changelog_page / 2).max(1))
    }

    pub(super) fn scroll_changelog(&mut self, lines: i32) {
        let next = i32::from(self.changelog_scroll) + lines;
        self.changelog_scroll = text::scroll(next);
    }

    pub(super) fn scroll_help(&mut self, lines: i32) {
        let next = i32::from(self.help_scroll) + lines;
        self.help_scroll = text::scroll(next);
    }

    pub(super) fn with_focused(&mut self, act: impl Fn(&mut dyn Listing)) {
        self.reset_scroll();
        act(self.stage_mut(self.focus).listing_mut());
    }

    pub(super) fn sync_filter(&mut self) {
        self.clear_selection();
        let filter = self.filter().map(str::to_string);
        for stage in Stage::ALL {
            self.stage_mut(stage)
                .listing_mut()
                .set_filter(filter.clone());
        }
        self.with_focused(|column| column.select_index_clamped(0));
    }
}
