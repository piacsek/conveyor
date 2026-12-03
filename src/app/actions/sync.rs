use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::app::column::deployment_key;
use crate::app::{Action, App, Context, Stage};
use crate::model::deployed::Deployment;
use crate::sources::failure::Failure;

use super::{Choice, Offer, WriteKind, offer};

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
        if let Err(message) = self.reconfirm('u', target.key(), Choice::Sync(target.clone())) {
            self.notice = Some(message);
            return Action::Continue;
        }
        self.start_write(target.key(), WriteKind::Sync(target.app.clone()));
        Action::Sync(target)
    }

    pub fn receive_sync(
        &mut self,
        target: &SyncTarget,
        result: &Result<(), Failure>,
    ) -> Option<(Stage, usize)> {
        let write = self.finish_write(target.key(), &WriteKind::Sync(target.app.clone()));
        let origin = write.as_ref().map(|write| (write.stage, write.tab));
        match result {
            Ok(()) => {
                self.notice = Some(format!("sync of {} started", target.app));
                Some(origin.unwrap_or((Stage::Deployed, self.stage(Stage::Deployed).active_tab())))
            }
            Err(failure) => {
                self.notice = Some(failure.to_string());
                self.fail(write, failure);
                None
            }
        }
    }
}
