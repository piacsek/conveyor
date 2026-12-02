# Phase 83: watch a pull request, conveyor reruns its flaky checks until they pass (#164)

## Context

Issue #164, the owner's. Babysitting a flaky check means coming back to press `S f` after every
failed run. This phase adds `w` to the My PRs `S` popup: a watched pull request gets its failed
runs rerun on each refresh, within a budget, and the watch ends on its own when rerunning no
longer makes sense. The follow-up #165 (merge on green, re-add to the merge queue) is not built
here; the watch keeps what it needs for it (the pull request's repo, number, head and tab).

## Verified facts (2026-12-02, at `e953ef2`)

- `w` is no Normal-mode key (`src/app/keymap.rs`: `q Esc 1-9 / ? c p b y Y r R d L S H z l h j
  k G g` and the configurable tab keys); `config::Key::parse` refuses only Normal-mode keys, so
  a user may bind `next_tab = "w"`, which still never reaches the popup (it has its own arm).
- `PullRequest::rerunnable_runs` gives the runs `f` reruns; `rerun_offer`/`send_rerun` start a
  `WriteKind::Rerun` write, `receive_rerun` marks the card on a failure, refreshes the column and
  `follow_up_prs` reloads My PRs 10 s later.
- The My PRs query has no `state`: a merged or closed pull request is only seen by leaving an
  `is:open` query. `[[prs.tab]]` queries are the user's, so one without `is:open` keeps it.
- `refresh::spawn` for My PRs sweeps every tab while `background_tabs` is on (the default); off,
  only the tab last asked for (`Ask::Watch`) is fetched on the interval, and `Ask::Once(tab)`
  fetches a tab once without moving the watched one.
- `Write`, `Failure` and the busy spinner are per row key (`column::pull_key`), across tabs.
- Under `--demo`, `Demo` refuses every write, so a rerun from a watch would fail and end it.

## Decided

Given by the orchestrator:

1. `w` in the My PRs `S` popup toggles `watch` / `unwatch`. Watch asks `y` in the confirm
   dialog (`watch #N <title>?`), rechecked through `App::reconfirm` like `m`; unwatch acts on the
   letter. Offered in My PRs only. Dim with a reason on a draft (`#N is a draft`), a queued
   pull request (`#N is in the merge queue`) and a merged or closed one (`#N is merged`, `#N is
   closed`).
2. In memory only (quitting ends it), keyed by the row key and pinned to the head it started on.
3. On each My PRs result for the watched pull request: checks still running → wait; failed
   with rerunnable runs and budget left → send the rerun `f` sends, one retry per rerun sent
   however many runs; all green → keep watching (merging is #165).
4. `prs.watch_retries`, default 5.
5. The watch ends with a footer line, and a failure mark where it is a failure, on the states
   in the table below.
6. The card: a cyan (`style::ACCENT`) eye after the pull request icon, U+F441 under `icons =
   "nerd"`, `◉` otherwise.
7. The watched pull request's tab keeps refreshing while another tab is on screen.
8. The eye shows in `docs/details.png` and `docs/plain.png`.

Decided by the builder (smallest option, reversible by a later pull request):

- The popup labels are `watch` and `unwatch`, like the other one-word labels; the footer says
  `watching #N` and `stopped watching #N` (`stopped watching #N: <reason>` when it ends itself).
- While anything still runs, the watch waits even when another run already failed: the failed
  runs are rerun together once the rest settle, so one retry covers them all.
- A rerun the watch sent quiets the watch for `FOLLOW_UP` (10 s) after its answer: the first
  refresh after a rerun often still lacks the rerun's checks (`src/app/AGENTS.md`, `u` bullet).
  It also waits while any write on the pull request is in flight (its own rerun or a key).
- A failed check whose run has not concluded yet, or whose workflow has a newer run still
  running, counts as running: the watch waits, since it becomes rerunnable shortly. Only a
  failure with no run at all (a status, another app) ends it as "cannot be rerun".
- Any rerun that lands on a watched row quiets the watch for 10 s, a rerun sent by hand with
  `f` included, so the watch never reruns a run that is already rerunning. Only the watch's own
  rerun failing ends it.
- A rerun answered while its tab is not on screen refreshes that tab once (`RefreshOnce`), so the
  fetcher stays on the tab on screen.
- Review round 2, by design rather than another special case: a letter in the `S` popup and a
  `y` in the confirm dialog are refused with the busy footer line while any write runs on their
  row (unwatch excepted), so no background writer can put a user's write beside its own; and
  the watch starts no write while the popup or the dialog is open on its row.
- `w` is dimmed on conflicts (`#N has conflicts with its base`) and on changes requested
  (`changes were requested on #N`), which would end the watch at once.
- While a write runs on a watched row, `S` opens the popup with `w  unwatch` alone, so a watch
  can always be stopped; every other letter stays refused until the write answers.
- A rerun that timed out (`may be rerunning`) does not end the watch: it may have happened, as
  for every write. A rerun where any run failed ends it; the rerun's own mark stays on the card.
- Ending on a push, on leaving the query and on a merge or close is not a failure: footer only.
  Conflicts, changes requested, an exhausted budget and a failing check with nothing to rerun
  mark the card (`! watch failed: <reason>`).
- All green says so through the card's own `✓` beside the eye; no extra line (#165 will act on
  it).
- `watch_retries = 0` is allowed: the watch then reruns nothing and ends at the first failure with `reruns are off (prs.watch_retries = 0)`.
  Nothing named breaks with any `u32`, so `src/config/values.rs` refuses nothing for it; TOML
  refuses a negative value or one past `u32` itself.
- `state` is added to the pull request query, so a merged or closed pull request a query
  without `is:open` still lists ends the watch and dims `w`.
- A watch belongs to the tab it was started in: only that tab's results judge it, so another
  tab whose query does not hold the pull request does not end it. The eye shows on every tab
  that lists the row, like the busy spinner.
- Keeping the tab fresh: with `background_tabs` on, every tab is already swept on the interval,
  so nothing is added. With it off, a watch whose tab is not on screen asks `Ask::Once` for it
  every `refresh_secs` from the tick (`Request::RefreshOnce`), so `src/refresh.rs` does not
  change.
- Starting a watch asks a refresh of its tab, so the first judgement uses fresh rows.
- The help's `S` line and the README key table gain `watch`.
- Screenshots: `scripts/screenshots.sh` presses `S w y` on the first demo card (its `e2e` check
  runs forever in the demo, so the watch waits and never writes) before the `details` and
  `plain` shots.

## Design

- `src/app/actions/watch.rs`: `WatchTarget { number, repo, title, head_oid }`, `Choice::Watch`,
  `Choice::Unwatch`, `Pending::Watch`, and `Watch { target, tab, retries, rerun, quiet_until,
  ask_at }` in `App::watches`. `Context` carries the watched keys so `PrsStage::offers` builds
  the toggle.
- `App::receive` judges the watches of `(Stage::Prs, tab)` after the rows land (`Ok` only) and
  queues what to send in an outbox `run()` drains after every input; the tick does the same for
  the hidden-tab refresh.
- The rerun goes through the same `start_write`/`Action::Rerun` path as `f`, with the stage and
  tab of the watch, not of the focus; `receive_rerun` tells the watch how its rerun went.
- `pr_row` takes `watched`; `card()` takes a list of icons instead of one.

### States

| External state on a result of the watch's tab | What conveyor does | Card and footer |
| --- | --- | --- |
| A check still running (rollup or any check pending) | waits | eye; check glyph `●` |
| A failed check whose run has no conclusion yet, or a newer run of its workflow still running | waits | eye; `✗` |
| A rerun sent by hand (`f`) on the watched row answered | waits 10 s, retries unchanged | eye |
| All finished, a failure with rerunnable runs, budget left | sends the rerun, one retry | eye; spinner and `rerunning…`; footer `rerunning #N…` |
| A rerun of the watch in flight, or any write on the row | waits | eye; spinner |
| Within 10 s after its rerun answered | waits | eye |
| All finished, failures rerunnable, `watch_retries = 0` | ends | `! watch failed: reruns are off (prs.watch_retries = 0)` |
| All finished, failures rerunnable, budget used up | ends | no eye; `! watch failed: still failing after N reruns`; footer `stopped watching #N: still failing after N reruns` |
| All finished, a failure with nothing rerunnable (a status, another app) | ends | no eye; `! watch failed: a failing check cannot be rerun`; footer the same reason |
| All green, or no checks | keeps watching | eye; `✓` |
| Head sha differs from the pinned one | ends | no eye; footer `stopped watching #N: new commits were pushed` |
| `mergeStateStatus` `DIRTY` | ends | `! watch failed: has conflicts with its base`; footer the same |
| `reviewDecision` `CHANGES_REQUESTED` | ends | `! watch failed: changes were requested`; footer the same |
| `reviewDecision` `REVIEW_REQUIRED` | keeps going | eye |
| `state` `MERGED` / `CLOSED` | ends | footer `stopped watching #N: it was merged` / `it was closed` |
| Turned into a draft | ends | footer `stopped watching #N: it is a draft` |
| Joined the merge queue (#165 revisits it) | ends | footer `stopped watching #N: it joined the merge queue` |
| `S` popup or confirm dialog open on its row | waits; judged again on the next result | eye |
| Not in the tab's rows any more | ends | footer `stopped watching #N: it left My PRs` |
| The rerun the watch sent failed (any run) | ends | the rerun's own mark (`! rerun failed: …`); footer `stopped watching #N: its rerun failed` |
| The rerun timed out | keeps watching (quiet 10 s) | `! may be rerunning` |
| `w` (unwatch) | ends | footer `stopped watching #N` |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| The watched tab's results while another tab is on screen | with `background_tabs` off, asked once per `refresh_secs` from the tick | judged on each result | the same fetcher; a one-off waits behind the one running |
| The pull request leaving the query | the watch ends, footer only | none | other tabs keep their own rows |
| A refresh failing | nothing judged; the watch keeps waiting | the next result judges it | the column's own error shows as today |
| `gh run rerun` | the rerun's failure ends the watch | none | the `rerun worker`, one rerun after another |

### Drawn text

| Case | The title line |
| --- | --- |
| Narrowest column | the eye takes two cells (glyph and space) like the pull request icon; the title is cut one cell earlier with `…`, measured in cells |
| CJK title | measured in display width; the eye is one cell, so the right-aligned age stays in place |

## Tasks

1. The plan, the metrics backfill and this phase's rows.
2. `prs.watch_retries` in the config and `conveyor config`.
3. `state` on the pull request.
4. `w` in the popup: offers, confirm, unwatch, footer.
5. The judgement on each result, the rerun, its answer, the end states and marks.
6. The hidden tab's refresh.
7. The eye on the card.
8. Help, README, `src/app/AGENTS.md`, `src/ui/AGENTS.md`, screenshots, the fragment.

## Outcome

- `w` in the My PRs `S` popup watches and unwatches; the watch reruns failed runs through the
  `f` write, judged on each result of its own tab, and ends on every state of the table above.
  `prs.watch_retries` (default 5) is in `conveyor config` and the README's config block.
- The pull request query reads `state`, so a merged or closed pull request a query without
  `is:open` still lists ends the watch and dims `w`.
- `card()` takes a list of icons; the eye is `style::eye`. The help's `S` line and the README
  key table gain `watch`.
- `scripts/screenshots.sh` watches `#4821` (`j S w y`) before the `details` and `plain` shots;
  the first demo card is the queued `#4827`, which `w` refuses. `docs/demo.gif` was recorded
  again, since its `S` popup gained the `w` line.
- Review: three rounds, closed at the owner's three-round limit with no must left. Round 1: the
  watch gave up on a failed check whose run had not concluded (must), a rerun sent by hand did
  not quiet it, a hidden tab's rerun answer moved the fetcher, unwatch was unreachable during the
  watch's rerun. Round 2 found a second hole where the watch's writes meet the user's, so it was
  fixed by design: a popup letter or a confirm `y` is refused while any write runs on its row,
  and the watch starts no write while the popup or the dialog is open on its row. Round 3's
  should (a watch waiting forever behind a job waiting for an approval) is #170; its minors are
  listed in the pull request under "Not fixed here".
- CI's `check` failed once on `queue_tabs::a_rerun_landing_after_a_queue_switch_refreshes_the_repository_it_started_on`:
  round 1's hidden-tab `RefreshOnce` applied to every stage, so a Main builds rerun landing on
  a hidden tab sent `RefreshOnce` where that test pins `Refresh`. It now applies to My PRs only.
- Tests: `tests/watch/` (popup, judgement, tabs, card, busy), `tests/cli.rs` (the key in `conveyor
  config`), `tests/parse_prs.rs` (`state`), the help and two snapshots.

## Hurdles

- `process` The worktree was created before the sweep (#166) merged; nothing was pushed yet, so it was fast-forwarded to `origin/main` before the first push → none
- `review-loop` Round 2 found a second hole where the watch's background writes met the user's writes; patched twice, then fixed by design (refuse any letter or `y` on a busy row, no watch write while a prompt targets its row) → code
- `process` The full suite with `--run-ignored all` ran locally only after CI failed: a round 1 fix had changed a Main builds behaviour pinned by `tests/queue_tabs`, since the override runs only the touched tests → none
- `tooling` The first screenshot run watched the queued first demo card, which `w` refuses, so no eye showed; the keys now select `#4821` first → code
