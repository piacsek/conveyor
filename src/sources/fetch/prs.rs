use crate::config::Config;
use crate::model::prs::Prs;
use crate::sources::failure::Failure;
use crate::sources::github::Github;

pub const PRS_QUERY: &str = include_str!("../queries/prs.graphql");
const PR_CHECKS_QUERY: &str = include_str!("../queries/pr_checks.graphql");
const MAX_CHECK_PAGES: usize = 10;

pub fn fetch_prs(
    gh: &impl Github,
    config: &Config,
    tab: usize,
    pages: usize,
) -> Result<Prs, Failure> {
    let tab = config
        .prs
        .tabs()
        .into_iter()
        .nth(tab)
        .ok_or_else(|| format!("no My PRs tab {}", tab + 1))?;
    let first = tab.limit.unwrap_or(config.prs.limit);
    let mut listed = Prs {
        pages: pages.max(1),
        ..Prs::default()
    };
    let mut after: Option<String> = None;
    for page in 0..listed.pages {
        let mut vars = vec![("q", tab.query.as_str().into()), ("first", first.into())];
        if let Some(cursor) = &after {
            vars.push(("after", cursor.as_str().into()));
        }
        let read =
            read_page(gh, &vars).and_then(|value| Ok((crate::model::prs::parse(&value)?, value)));
        let (rows, value) = match read {
            Ok(read) => read,
            Err(failure) if page > 0 => {
                listed.pages = page;
                listed.more = true;
                listed.failure = Some(failure);
                break;
            }
            Err(failure) => return Err(failure),
        };
        for mut pr in rows {
            pr.page = page;
            if !listed
                .prs
                .iter()
                .any(|kept| kept.number == pr.number && kept.repo == pr.repo)
            {
                listed.prs.push(pr);
            }
        }
        let (total, next) = crate::model::prs::page(&value);
        if page == 0 {
            listed.total = total.unwrap_or(listed.prs.len());
        }
        listed.more = next.is_some();
        after = next;
        if after.is_none() {
            listed.pages = page + 1;
            break;
        }
    }
    Ok(listed)
}

fn read_page(
    gh: &impl Github,
    vars: &[(&str, crate::sources::github::Variable)],
) -> Result<serde_json::Value, Failure> {
    let mut value = gh.graphql(PRS_QUERY, vars)?;
    if let Some(prs) = value
        .pointer_mut("/data/search/nodes")
        .and_then(|v| v.as_array_mut())
    {
        for pr in prs {
            read_remaining_checks(gh, pr)?;
        }
    }
    Ok(value)
}

fn read_remaining_checks(gh: &impl Github, pr: &mut serde_json::Value) -> Result<(), Failure> {
    let Some(id) = pr.get("id").and_then(|v| v.as_str()).map(str::to_string) else {
        return Ok(());
    };
    for _ in 0..MAX_CHECK_PAGES {
        let Some(contexts) = pr.pointer_mut("/statusCheckRollup/contexts") else {
            return Ok(());
        };
        let after = match contexts.get("pageInfo") {
            Some(page) if page.get("hasNextPage") == Some(&serde_json::Value::Bool(true)) => page
                .get("endCursor")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            _ => return Ok(()),
        };
        let mut next = gh.graphql(
            PR_CHECKS_QUERY,
            &[("id", id.as_str().into()), ("after", after.into())],
        )?;
        let Some(page) = next.pointer_mut("/data/node/statusCheckRollup/contexts") else {
            return Ok(());
        };
        let nodes = page
            .get_mut("nodes")
            .and_then(|v| v.as_array_mut())
            .map(std::mem::take)
            .unwrap_or_default();
        if let Some(kept) = contexts.get_mut("nodes").and_then(|v| v.as_array_mut()) {
            kept.extend(nodes);
        }
        contexts["pageInfo"] = page.get("pageInfo").cloned().unwrap_or_default();
    }
    Ok(())
}
