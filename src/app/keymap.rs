use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::config::Key;

use super::{Action, App, Mode, Request, Stage};

impl App {
    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        self.notice = None;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if control && key.code == KeyCode::Char('c') {
            return Action::Quit;
        }
        match self.mode {
            Mode::Help => {
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down if self.help_overflows => {
                        self.scroll_help(1)
                    }
                    KeyCode::Char('k') | KeyCode::Up if self.help_overflows => self.scroll_help(-1),
                    _ => self.mode = Mode::Normal,
                }
                Action::Continue
            }
            Mode::Changelog => {
                match key.code {
                    KeyCode::Char('d') if control => self.scroll_changelog(self.half_changelog()),
                    KeyCode::Char('u') if control => self.scroll_changelog(-self.half_changelog()),
                    KeyCode::Char('j') | KeyCode::Down => self.scroll_changelog(1),
                    KeyCode::Char('k') | KeyCode::Up => self.scroll_changelog(-1),
                    _ => self.mode = Mode::Normal,
                }
                Action::Continue
            }
            Mode::Confirm(_) => self.confirm(key),
            Mode::Manage(_) => self.manage(key),
            Mode::Batch(_) => self.batch_key(key),
            Mode::Health(_) => self.health_key(key),
            Mode::Memory(_) => self.memory_key(key),
            _ if control && key.code == KeyCode::Char('d') => {
                self.scroll_details(1);
                Action::Continue
            }
            _ if control && key.code == KeyCode::Char('u') => {
                self.scroll_details(-1);
                Action::Continue
            }
            Mode::Filter(_) => self.handle_filter_key(key),
            Mode::Normal => self.handle_normal_key(key),
        }
    }

    fn handle_filter_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Char(_) if key.modifiers.contains(KeyModifiers::CONTROL) => Action::Continue,
            KeyCode::Char(c) => self.edit_filter(|q| q.push(c)),
            KeyCode::Backspace => self.edit_filter(|q| {
                q.pop();
            }),
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                if self.query.as_deref() == Some("") {
                    self.query = None;
                }
                self.sync_filter();
                Action::Continue
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.clear_filter();
                Action::Continue
            }
            KeyCode::Tab | KeyCode::BackTab => Action::Continue,
            _ => self.handle_normal_key(key),
        }
    }

    fn edit_filter(&mut self, edit: impl FnOnce(&mut String)) -> Action {
        if let Mode::Filter(query) = &mut self.mode {
            edit(query);
            self.query = Some(query.clone());
        }
        self.sync_filter();
        Action::Continue
    }

    fn clear_filter(&mut self) {
        self.query = None;
        self.sync_filter();
    }

    fn escape(&mut self) {
        if self.clear_selection() {
            return;
        }
        if self.details {
            self.details = false;
            self.reset_scroll();
        } else if self.zoom {
            self.zoom = false;
        } else if let Some(subject) = self.selected_failure().map(|failure| failure.subject) {
            self.clear_failure(self.focus, subject);
        } else if self.query.is_some() {
            self.clear_filter();
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) -> Action {
        let pending_g = std::mem::take(&mut self.pending_g);
        let keys = &self.config.ui.keys;
        if pressed(keys.next_tab, key) {
            return self.switch_tab(|tab, count| (tab + 1) % count);
        }
        if pressed(keys.previous_tab, key) {
            return self.switch_tab(|tab, count| (tab + count - 1) % count);
        }
        match key.code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Esc => self.escape(),
            KeyCode::Char(digit @ '1'..='9') => {
                let index = digit as usize - '1' as usize;
                return self.switch_tab(|_, _| index);
            }
            KeyCode::Char('/') => {
                let current = self.query.clone().unwrap_or_default();
                self.query = Some(current.clone());
                self.mode = Mode::Filter(current);
                self.sync_filter();
            }
            KeyCode::Char('?') => {
                self.help_scroll = 0;
                self.mode = Mode::Help;
            }
            KeyCode::Char('c') => {
                self.changelog_scroll = 0;
                self.mode = Mode::Changelog;
            }
            KeyCode::Char('p') => match self.pull_target() {
                Ok((_, url)) => return self.open(url),
                Err(message) => self.notice = Some(message),
            },
            KeyCode::Char('b') => match self.build_url() {
                Ok(url) => return self.open(url),
                Err(message) => self.notice = Some(message),
            },
            KeyCode::Char('y') => match self.pull_target() {
                Ok((number, url)) => {
                    self.notice = Some(format!("copied #{number}"));
                    return Action::Copy(url);
                }
                Err(message) => self.notice = Some(message),
            },
            KeyCode::Char('Y') => match self.build_url() {
                Ok(url) => {
                    self.notice = Some("copied the build URL".to_string());
                    return Action::Copy(url);
                }
                Err(message) => self.notice = Some(message),
            },
            KeyCode::Char('r') => {
                if self.focus == Stage::Deployed {
                    self.retry_compares();
                }
                return Action::Refresh(self.focus);
            }
            KeyCode::Char('R') => {
                self.retry_compares();
                return Action::RefreshEach(&Stage::ALL);
            }
            KeyCode::Char('d') => {
                self.details = !self.details;
                self.reset_scroll();
            }
            KeyCode::Char('L') => return self.toggle_log(),
            KeyCode::Char('S') => self.ask_to_manage(),
            KeyCode::Char('H') => return self.open_health(),
            KeyCode::Char('z') => self.zoom = !self.zoom,
            KeyCode::Char('Z') => self.zen = !self.zen,
            KeyCode::Char('l') if self.focus != Stage::Deployed => self.refocus(Stage::next),
            KeyCode::Char('h') if self.focus != Stage::Prs => self.refocus(Stage::previous),
            KeyCode::Char('j') | KeyCode::Down => {
                self.clear_selection();
                self.with_focused(|c| c.next());
                self.ask_more();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.clear_selection();
                self.with_focused(|c| c.previous());
            }
            KeyCode::Char('G') => {
                self.clear_selection();
                self.with_focused(|c| c.last());
                self.ask_more();
            }
            KeyCode::Char('J') => {
                self.extend_selection(|c| c.next());
                self.ask_more();
            }
            KeyCode::Char('K') => self.extend_selection(|c| c.previous()),
            KeyCode::Char('g') if pending_g => {
                self.clear_selection();
                self.with_focused(|c| c.first());
            }
            KeyCode::Char('g') => self.pending_g = true,
            _ => {}
        }
        Action::Continue
    }
}

impl App {
    fn ask_more(&mut self) {
        if self.focus != Stage::Prs {
            return;
        }
        if let Some(tab) = self.prs.ask_more() {
            self.outbox.push(Request::MorePrs(tab));
        }
    }
}

fn pressed(bound: Key, key: KeyEvent) -> bool {
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    match bound {
        Key::Char(c) => key.code == KeyCode::Char(c) && !control,
        Key::Tab => key.code == KeyCode::Tab,
        Key::BackTab => key.code == KeyCode::BackTab,
        Key::Ctrl(c) => key.code == KeyCode::Char(c) && control,
    }
}
