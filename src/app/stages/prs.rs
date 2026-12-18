use std::time::SystemTime;

use crate::app::actions::{conflicts, offer, rerun_offer, watch_offer};
use crate::app::{
    CheckoutTarget, Choice, Column, Listing, Menu, MergeTarget, Offer, Rerun, Row, StatusTarget,
    UpdateTarget,
};
use crate::config::UpdateMethod;
use crate::model::prs::{MergeState, PrState, PullRequest, StatusChange};
use crate::text::short_repo;

use super::{Context, Rows, StageView};

#[derive(Debug, Clone)]
pub struct PrsStage {
    names: Vec<String>,
    tabs: Vec<Column<PullRequest>>,
    paging: Vec<Paging>,
    active: usize,
}

#[derive(Debug, Clone, Default)]
struct Paging {
    total: usize,
    more: bool,
    pages: usize,
    partial: bool,
    kept: Vec<u64>,
    asked: Option<usize>,
    user: Option<u64>,
}

impl PrsStage {
    pub fn new(names: Vec<String>) -> Self {
        Self {
            tabs: names.iter().map(|_| Column::default()).collect(),
            paging: names.iter().map(|_| Paging::default()).collect(),
            names,
            active: 0,
        }
    }

    pub fn total(&self) -> usize {
        self.paging[self.active].total
    }

    pub fn more_in(&self, tab: usize) -> bool {
        self.paging.get(tab).is_some_and(|paging| paging.more)
    }

    pub fn pages_in(&self, tab: usize) -> usize {
        self.paging.get(tab).map_or(0, |paging| paging.pages)
    }

    pub fn ask_more_in(&mut self, tab: usize) -> bool {
        let Some(paging) = self.paging.get_mut(tab) else {
            return false;
        };
        let asks = paging.more && paging.asked.is_none();
        if asks {
            paging.asked = Some(paging.pages);
        }
        asks
    }

    pub fn loading(&self) -> bool {
        self.paging[self.active].asked.is_some()
    }

    pub fn ask_more(&mut self) -> Option<usize> {
        let column = &self.tabs[self.active];
        let last = column.visible().len().checked_sub(1)?;
        if column.filter.is_some() || column.list.selected() != Some(last) {
            return None;
        }
        let picked = column.selected().map(Row::key);
        let asked = self.ask_more_in(self.active);
        if self.paging[self.active].asked.is_some() {
            self.paging[self.active].user = picked;
        }
        asked.then_some(self.active)
    }

    pub fn keep_cursor_when_a_page_lands(&mut self) {
        self.paging[self.active].user = None;
    }

    pub fn fetch_failed(&mut self, tab: usize) {
        if let Some(paging) = self.paging.get_mut(tab) {
            paging.asked = None;
            paging.user = None;
            paging.partial = false;
        }
    }

    pub fn read_in(&self, tab: usize, key: u64) -> Option<&PullRequest> {
        if self.kept_in(tab, key) {
            return None;
        }
        self.tabs.get(tab)?.all().iter().find(|pr| pr.key() == key)
    }

    pub fn kept_in(&self, tab: usize, key: u64) -> bool {
        self.paging
            .get(tab)
            .is_some_and(|paging| paging.kept.contains(&key))
    }

    pub fn column(&self) -> &Column<PullRequest> {
        &self.tabs[self.active]
    }

    pub fn tab(&self, tab: usize) -> Option<&Column<PullRequest>> {
        self.tabs.get(tab)
    }

    pub fn column_mut(&mut self) -> &mut Column<PullRequest> {
        &mut self.tabs[self.active]
    }

    pub fn parent_of(&self, pr: &PullRequest) -> Option<&PullRequest> {
        self.tabs.iter().flat_map(Column::all).find(|other| {
            other.state == PrState::Open
                && !other.cross_repository
                && other.key() != pr.key()
                && other.repo == pr.repo
                && other.head_ref == pr.base_ref
        })
    }

    pub fn label(&self, repo: &str, number: u64) -> String {
        let others: Vec<&str> = self
            .column()
            .all()
            .iter()
            .map(|pr| pr.repo.as_str())
            .filter(|other| *other != repo)
            .collect();
        if others
            .iter()
            .any(|other| short_repo(other) == short_repo(repo))
        {
            format!("{repo}#{number}")
        } else if !others.is_empty() {
            format!("{}#{number}", short_repo(repo))
        } else {
            format!("#{number}")
        }
    }
}

impl StageView for PrsStage {
    fn listing(&self) -> &dyn Listing {
        self.column()
    }

    fn listing_mut(&mut self) -> &mut dyn Listing {
        self.column_mut()
    }

    fn receive(&mut self, tab: usize, rows: Rows, now: SystemTime) {
        if let (Rows::Prs(prs), Some(column), Some(paging)) =
            (rows, self.tabs.get_mut(tab), self.paging.get_mut(tab))
        {
            let before: Vec<u64> = column.all().iter().map(Row::key).collect();
            let partial = prs.failure.is_some();
            let fresh: Vec<u64> = prs.prs.iter().map(Row::key).collect();
            column.receive_keeping(prs.prs, now, |old| partial && old.page + 1 >= prs.pages);
            let landed =
                prs.failure.is_some() || paging.asked.is_none_or(|at| prs.pages > at || !prs.more);
            if let Some(failure) = prs.failure {
                column.fail(failure);
            } else if landed
                && paging.user.is_some()
                && column.selected().map(Row::key) == paging.user
            {
                let added = column
                    .visible()
                    .iter()
                    .position(|pr| !before.contains(&pr.key()));
                if added.is_some() {
                    column.list.select(added);
                }
            }
            *paging = Paging {
                total: prs.total,
                more: prs.more,
                pages: if partial {
                    paging.pages.max(prs.pages)
                } else {
                    prs.pages
                },
                partial,
                kept: column
                    .all()
                    .iter()
                    .map(Row::key)
                    .filter(|key| !fresh.contains(key))
                    .collect(),
                asked: paging.asked.filter(|_| !landed),
                user: paging.user.filter(|_| !landed),
            };
        }
    }

    fn listing_in_mut(&mut self, tab: usize) -> Option<&mut dyn Listing> {
        self.tabs
            .get_mut(tab)
            .map(|column| column as &mut dyn Listing)
    }

    fn holds(&self, key: u64) -> bool {
        self.tabs.iter().any(|column| column.holds(key))
    }

    fn tab_names(&self) -> &[String] {
        &self.names
    }

    fn active_tab(&self) -> usize {
        self.active
    }

    fn select_tab(&mut self, tab: usize) {
        self.column_mut().clear_filter();
        self.active = tab;
        self.column_mut().clear_filter();
    }

    fn pull_target(&self) -> Result<(u64, String), String> {
        self.column()
            .selected()
            .map(|pr| (pr.number, pr.url.clone()))
            .ok_or_else(|| "nothing selected".to_string())
    }

    fn build_url(&self, _: &Context) -> Result<String, String> {
        self.column()
            .selected()
            .and_then(|pr| {
                pr.checks_failures_first()
                    .into_iter()
                    .find(|check| !check.url.is_empty())
                    .map(|check| check.url.clone())
            })
            .ok_or_else(|| "no checks yet".to_string())
    }

    fn menu(&self, context: &Context) -> Result<Menu, String> {
        self.fresh(self.column().selected().map(Row::key))?;
        let pr = self.column().selected().ok_or("nothing selected")?;
        Ok(Menu {
            subject: pr.key(),
            title: format!("Manage {}", self.label(&pr.repo, pr.number)),
            offers: self.offers(pr, context),
        })
    }
}

impl PrsStage {
    pub fn offers_on(&self, key: u64, context: &Context) -> Result<Vec<Offer>, String> {
        self.fresh(Some(key))?;
        let pr = self
            .column()
            .all()
            .iter()
            .find(|pr| pr.key() == key)
            .ok_or("nothing selected")?;
        Ok(self.offers(pr, context))
    }

    fn fresh(&self, key: Option<u64>) -> Result<(), String> {
        let paging = &self.paging[self.active];
        let brought_back = paging.partial && key.is_some_and(|key| !paging.kept.contains(&key));
        if self.column().error.is_some() && !brought_back {
            return Err("the last refresh failed; press r and try again".to_string());
        }
        Ok(())
    }

    fn offers(&self, pr: &PullRequest, context: &Context) -> Vec<Offer> {
        let status = |change| {
            Ok(Choice::Status(StatusTarget {
                number: pr.number,
                repo: pr.repo.clone(),
                title: pr.title.clone(),
                head_oid: pr.head_oid.clone(),
                change,
            }))
        };
        let update = match context.config.prs.update_method {
            UpdateMethod::Merge => "update branch",
            UpdateMethod::Rebase => "rebase branch",
        };
        let queued = pr.queue_position.is_some();
        let draft = if pr.is_draft {
            offer('t', "mark ready", status(StatusChange::Ready))
        } else if queued {
            offer(
                't',
                "convert to draft",
                Err(format!("#{} is in the merge queue", pr.number)),
            )
        } else if context.landing(pr.key()) {
            offer('t', "convert to draft", Err(waiting(pr.number)))
        } else {
            offer('t', "convert to draft", status(StatusChange::Draft))
        };
        let auto = if pr.can_disable_auto_merge {
            offer(
                'a',
                "disable auto-merge",
                status(StatusChange::DisableAutoMerge {
                    node_id: pr.node_id.clone(),
                }),
            )
        } else if pr.can_enable_auto_merge {
            offer(
                'a',
                "enable auto-merge",
                status(StatusChange::EnableAutoMerge {
                    node_id: pr.node_id.clone(),
                    method: context.config.merge_method(&pr.repo),
                    head_oid: pr.head_oid.clone(),
                }),
            )
        } else {
            offer(
                'a',
                "enable auto-merge",
                Err(format!("GitHub does not allow it for #{}", pr.number)),
            )
        };
        let dequeue = if queued {
            status(StatusChange::Dequeue {
                node_id: pr.node_id.clone(),
            })
        } else {
            Err(format!("#{} is not queued", pr.number))
        };
        let merge = if pr.merge_queue_enabled {
            offer(
                'm',
                "add to merge queue",
                merge_target(pr, context).and_then(|_| {
                    status(StatusChange::Enqueue {
                        node_id: pr.node_id.clone(),
                        head_oid: pr.head_oid.clone(),
                        jump: false,
                    })
                }),
            )
        } else {
            offer('m', "merge", merge_target(pr, context).map(Choice::Merge))
        };
        let approve = if pr.viewer_did_author {
            Err(format!("you opened #{}", pr.number))
        } else if pr.viewer_approved_oid.as_deref() == Some(pr.head_oid.as_str()) {
            Err(format!("you already approved #{}", pr.number))
        } else {
            status(StatusChange::Approve {
                node_id: pr.node_id.clone(),
                head_oid: pr.head_oid.clone(),
            })
        };
        vec![
            merge,
            offer('u', update, update_target(pr, context).map(Choice::Update)),
            rerun_offer(rerun_target(pr)),
            draft,
            auto,
            offer('e', "leave the merge queue", dequeue),
            offer(
                'c',
                "check out locally",
                Ok(Choice::Checkout(checkout_target(pr, context))),
            ),
            offer('x', "close PR", status(StatusChange::Close)),
            offer('v', "approve", approve),
            watch_offer(pr, context.watching(pr.key())),
        ]
    }
}

fn merge_target(pr: &PullRequest, context: &Context) -> Result<MergeTarget, String> {
    if pr.is_draft {
        return Err(format!("#{} is a draft", pr.number));
    }
    if pr.queue_position.is_some() {
        return Err(format!("#{} is already queued", pr.number));
    }
    Ok(MergeTarget {
        number: pr.number,
        repo: pr.repo.clone(),
        title: pr.title.clone(),
        head_oid: pr.head_oid.clone(),
        method: context.config.merge_method(&pr.repo),
    })
}

fn update_target(pr: &PullRequest, context: &Context) -> Result<UpdateTarget, String> {
    if context.landing(pr.key()) {
        return Err(waiting(pr.number));
    }
    if pr.queue_position.is_some() {
        return Err(format!(
            "#{} is in the merge queue; updating it would drop it",
            pr.number
        ));
    }
    if pr.merge_state == MergeState::Dirty {
        return Err(conflicts(pr.number));
    }
    Ok(UpdateTarget {
        number: pr.number,
        repo: pr.repo.clone(),
        title: pr.title.clone(),
        head_oid: pr.head_oid.clone(),
        method: context.config.prs.update_method,
    })
}

fn rerun_target(pr: &PullRequest) -> Result<Rerun, String> {
    let run_ids = pr.rerunnable_runs();
    let label = match run_ids.len() {
        0 => return Err("no finished failing run to rerun".to_string()),
        1 => format!("#{}", pr.number),
        runs => format!("#{} ({runs} runs)", pr.number),
    };
    Ok(Rerun {
        repo: pr.repo.clone(),
        run_ids,
        label,
    })
}

fn waiting(number: u64) -> String {
    format!("waiting for My PRs to catch up with #{number}")
}

fn checkout_target(pr: &PullRequest, context: &Context) -> CheckoutTarget {
    CheckoutTarget {
        number: pr.number,
        repo: pr.repo.clone(),
        dir: context
            .config
            .repo
            .iter()
            .filter(|repo| repo.name.eq_ignore_ascii_case(&pr.repo))
            .find_map(|repo| repo.path.clone()),
    }
}
