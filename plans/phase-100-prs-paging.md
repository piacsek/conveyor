# Phase 100: My PRs shows how many pull requests you really have and loads more as you reach the end of the list (#259)

## Context

Issue #259, the owner's. My PRs reads one page of at most `limit` pull requests and its title
counts that page, so with 46 open and `limit = 20` the title reads `PRs (20)` and 26 never show.
Raising `limit` is no way out: GitHub answers the query with `HTTP 504` past about 35 pull
requests on repositories with many checks. The title now counts `issueCount`, moving onto the
last loaded row loads the next page, and every refresh reads every page loaded so far.

## Verified facts (2026-12-13, at `22f9912`)

- `queries/prs.graphql` asks `search(query: $q, type: ISSUE_ADVANCED, first: $first)` with
  `issueCount` but no cursor and no `pageInfo`; `model::prs::parse` never reads `issueCount`.
- `fetch_prs(gh, config, tab)` makes one search call plus the extra pages of checks per pull
  request; `src/sources/fetch.rs` is 669 lines, so the paging goes to a file of its own.
- `refresh::spawn` runs the My PRs fetcher on one thread: two fetches of it never overlap, so a
  page count kept beside it is never read by two fetches at once.
- `refresh::wait` keeps every `Ask::Once` beside the latest `Ask::Watch`, and `Schedule` dedups
  the one-offs and fetches them next without moving the interval.
- `Column::receive` merges the fresh rows onto the old order, drops rows it did not fetch and
  sorts by `Row::rank` (queued, open, drafts); the selection follows its row key.
- A watch whose row is gone from its tab sends one `Request::PrState`; `OPEN` or `CLOSED` ends
  it with `it left My PRs`, `MERGED` with `#N merged`.
- `End` is bound to nothing today; only `G` selects the last row.
- The demo's `prs.json` holds 5 pull requests with `issueCount: 4`, and `demo::config` replaces
  the user's whole `[prs]`.

## Decided

1. The page count lives beside the fetcher, not in `App`: `refresh::Pages` (one `loaded` and
   one `wanted` count per tab, shared by `main`'s request handler and the fetch closure). Every
   fetch reads `wanted` pages chained by cursor. `Request::MorePrs(tab)` raises `wanted` to
   `loaded + 1` only while the two are equal, and only then is `Ask::Once(tab)` sent, so a
   burst, or a second ask while the page loads, costs no second fetch. The ask goes as a
   one-off so the interval and the watched tab do not move.
2. A fetch that succeeds sets `loaded` to the pages it read for. A later page that fails ends
   the read there: the result carries the pages that loaded and the failure (the column takes
   those rows and shows the error), and `loaded` and `wanted` drop back to the pages that
   loaded, so page 1 keeps refreshing and the next move asks again (review round 1: one failing
   page used to stop every refresh). A first page that fails fails the fetch; when it was the
   fetch of a new page, `wanted` goes back to `loaded`. A refresh running while the ask arrives reads the
   old count and lands first; the one-off reads the new count next. Neither drops rows: each
   result is every page loaded so far.
3. `App` asks on `j`/`↓` and `G` when the move ends on the last visible row, no filter is on, the
   tab's last result said more exist and no ask of that tab is waiting. The ask waits until a
   result that read more pages than when it was sent lands, a result says no more exist, or the
   tab's fetch fails. Staying on the row asks nothing. The page lands with the first row it added
   selected, in on-screen order, unless the user moved since asking, since its rows can sort above the row the move ended on (review
   round 2); a refresh or a page a watch asked for keeps the selection. `End` stays unbound: the issue names it,
   but it is no key today, and adding one changes the help and the README; a later PR can add it.
4. The result (`model::prs::Prs`) carries the rows, `issueCount`, whether more exist and the
   pages read. Rows repeated across pages (a pull request that moved while the pages were read)
   are kept once, the first time. A missing `issueCount` reads as the number of rows.
5. Title: `PRs (<issueCount>)`; with a filter, `(<visible>/<loaded>)` as the issue decides.
   Under the last card while an ask waits: a dim `loading <loaded+1>–<min(loaded+limit,
   total)> of <total>…`, cut to the card width.
6. A watch whose row is gone reads its state first, every time: `MERGED` or `CLOSED` ends it as
   before, with no page walk, so a merge ends it even while a page fails. Only an `OPEN` read
   while its tab has more pages unread asks for the next page, the way a move onto the last row
   does, and the next result still without the row reads again, until the row is back or no
   more pages exist; that walk is bounded by `issueCount / limit`. Round 1 walked the pages
   before reading, which could wait forever on a failing page (review round 2). On a tab of more
   than one page it reads only once the row is missing from two results in a row, since a row
   closing between two page reads shifts the next page past one row. The pages a watch asked
   for stay loaded (`docs/known-limits.md`).
7. The demo pages `prs.json` by `first` and `after` (the cursor is the offset), its
   `issueCount` becomes 5, and `demo::config` keeps the user's `[prs] limit`, so the e2e test
   with `limit = 2` walks three pages. The demo tabs set no limit, so the demo draws the same.

## States

| What the tab's last result said | Move onto the last row | Title | Under the last card |
| --- | --- | --- | --- |
| nothing yet (loading) | nothing | `PRs` | `fetching…` |
| all loaded (`more` false) | nothing | `PRs (N)` | nothing |
| more exist, no ask waiting | `MorePrs(tab)` | `PRs (total)` | nothing until the ask |
| more exist, ask waiting | nothing | `PRs (total)` | `loading a–b of total…` |
| more exist, filter on | nothing | `PRs (visible/loaded)` | nothing |
| the new page failed | nothing until the next move | `PRs (total) ⚠` | nothing; the error in the footer |
| zero results | nothing | `PRs (0)` | `no open pull requests` |

| Watch's row | Tab | The watch |
| --- | --- | --- |
| gone | one page | reads its state: `MERGED` ends `#N merged`, `CLOSED` `it left My PRs` |
| gone | several pages | reads its state once the row is missing from two results in a row |
| read `OPEN` | more pages, no ask waiting | asks `MorePrs(tab)`, reads again on the next result |
| read `OPEN` | more pages, ask waiting | reads again on the next result |
| read `OPEN` | a later page failed | reads again on the next result; the second time, `it left My PRs` |
| read `OPEN` | all loaded | `it left My PRs` (as before) |
| back | any | starts over |

## What it reads from outside

| Read | Missing or changed in between |
| --- | --- |
| `issueCount` | missing: the number of rows read |
| `pageInfo.hasNextPage`, `endCursor` | missing: no more pages; the list moving between two pages repeats or skips a row until the next refresh |
| a later page | fails: the column takes the pages that loaded and shows the error, the page count drops back to them |

## Text in narrow places

| Where | Narrowest column | CJK title |
| --- | --- | --- |
| title `PRs (46)` | cut like every title | not in the line |
| `loading 21–40 of 46…` | cut to the card width | not in the line |

## Outcome

### Sweep

Phases 100 to 99: nothing to read, since the phase 95 sweep (#251) read phases 83 to 99; the owner decided on #238 that this phase opens with this line, and the next sweep reads from phase 100.

### Built

- `fetch_prs(gh, config, tab, pages)` (moved to `src/sources/fetch/prs.rs`, since `fetch.rs` was
  at 669 lines) reads `pages` pages by cursor into `model::prs::Prs`.
- `refresh::Pages` keeps the pages per tab beside the fetcher; `Request::MorePrs(tab)` reaches
  it through `main`, which sends `Ask::Once(tab)` only when `Pages::ask` raised the count, so
  `refresh::wait` and `Schedule` are unchanged.
- `PrsStage` keeps each tab's total, whether more exist, the pages read and the waiting ask;
  `keymap` asks after `j`/`↓` and `G`. The title reads the total, the last card the loading line.
- A watch whose row is gone reads its state first; an `OPEN` read asks for the next page until
  the row is back or none are left; on a tab of several pages it reads after two results
  without its row. A later page that fails delivers the pages that loaded and prunes no mark.
- A page the user asked for selects the first row it added.
- The demo pages its answers, `prs.json` counts 5, and `demo::config` keeps `[prs] limit`; the
  existing demo test that pinned the demo's own limit lost that line. The My PRs demo tests moved
  to `tests/demo_prs.rs`, since `tests/demo.rs` reached 701 lines.
- No screenshot changed: the demo's title already read 5 rows and the loading line needs a
  second page.
- Skipped: `End` as a key (decision 3).

## Hurdles

- `test-seam` `demo::config` replaced the user's whole `[prs]`, and a demo test pinned that the user's `limit` never reached the demo, so the e2e walk of the pages needed that pin dropped → code
- `design` round 1 found the watch parked for good after an `OPEN` read while pages were unread, a later page's failure stopping every refresh, and a row skipped at a page boundary ending a watch; the watch now asks for pages, a failing later page delivers what loaded, and a multi-page tab reads after two misses → code
- `design` round 2 found the page walk costly and able to wait forever on a failing page, a page landing above the selected row, and a partial result clearing marks of rows it did not read; the watch now reads first, the user's page selects its first new row, and a partial result prunes nothing → code
- `design` round 4 found an `OPEN` watch asking forever for a page that keeps failing, and a tab that shrank still counted as its old pages; the watch now ends after its second failed walk, and a fetch reports the pages it read → code
- `test-seam` a filter test typed `b`, which every invented row matches through `acme/webapp`, so it failed on its data, not on the code, until it typed `#2` → none
