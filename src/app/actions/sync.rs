use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::column::deployment_key;
use crate::app::{Action, App, Context, Stage};
use crate::model::deployed::Deployment;
use crate::sources::failure::Failure;

use super::{Choice, Offer, WriteKind, may_have_happened, offer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncTarget {
    pub env: String,
    pub target: String,
    pub app: String,
    pub behind: usize,
}

impl SyncTarget {
    pub fn key(&self) -> u64 {
        deployment_key(&self.env, &self.target)
    }
}

pub(in crate::app) fn sync_offer(row: &Deployment, context: &Context) -> Offer {
    let env = &row.env;
    let choice = match (&row.argocd_app, context.behind_main(row)) {
        (None, _) => Err(format!("no argocd_app for {env}")),
        (Some(_), _) if row.error.is_some() => Err(format!("can't read {env}; press r")),
        (Some(_), None) => Err(format!("can't tell how far {env} is behind main")),
        (Some(_), Some(0)) => Err(format!("{env} is up to date with main")),
        (Some(app), Some(behind)) => Ok(Choice::Sync(SyncTarget {
            env: env.clone(),
            target: row.target.clone(),
            app: app.clone(),
            behind,
        })),
    };
    offer('u', "sync", choice)
}

impl App {
    pub(super) fn confirm_sync(&mut self, key: KeyEvent, target: SyncTarget) -> Action {
        if key.code != KeyCode::Char('y') || !key.modifiers.is_empty() {
            self.notice = Some("sync cancelled".to_string());
            return Action::Continue;
        }
        if self.main_moved(&target) {
            self.notice = Some("main moved; press S again".to_string());
            return Action::Continue;
        }
        if let Err(message) = self.reconfirm('u', target.key(), Choice::Sync(target.clone())) {
            self.notice = Some(message);
            return Action::Continue;
        }
        self.start_write(target.key(), WriteKind::Sync(target.app.clone()));
        Action::Sync(target)
    }

    fn main_moved(&self, target: &SyncTarget) -> bool {
        let Ok(menu) = self.menu() else {
            return false;
        };
        menu.subject == target.key()
            && menu.offers.iter().any(|offer| match &offer.choice {
                Ok(Choice::Sync(fresh)) => fresh.app == target.app && fresh.behind != target.behind,
                _ => false,
            })
    }

    pub fn receive_sync(
        &mut self,
        target: &SyncTarget,
        result: &Result<(), Failure>,
    ) -> Option<(Stage, usize)> {
        let write = self.finish_write(target.key(), &WriteKind::Sync(target.app.clone()));
        let origin = write.as_ref().map(|write| (write.stage, write.tab));
        match result {
            Ok(()) => self.notice = Some(format!("sync of {} started", target.app)),
            Err(failure) => {
                self.notice = Some(failure.to_string());
                self.fail(write, failure);
            }
        }
        may_have_happened(result)
            .then(|| origin.unwrap_or((Stage::Deployed, self.stage(Stage::Deployed).active_tab())))
    }
}
