# src/app

The keys, the `S` popup and its actions, the jobs state, refreshes and row order. Rules and working agreements are in the root `AGENTS.md`.

## Behaviour that is easy to break

- **Errors stay inside the TUI.** A failed action or fetch sets an error drawn in the footer
  or column title, and a failed action also marks its card; the app never exits on it. Each
  holds a `sources::failure::Failure`, so its kind travels with its text: `Column::error`, a
  Deployed row's `error` and `pods_error`, `JobsState::Failed`, `LogState::Failed`, and the
  `kind` of a card's mark (`app::Failure`, set by `fail`). A rerun of several runs marks the
  card with the first failed run's kind. Update's conflicts read `Other`. What a card does with
  a kind is a later issue.
- **Draw before the first read.** `run()` renders, then waits for input.
- **The filter is a value, editing is a mode.** `App.query` is the live filter on all four
  columns; `Mode::Filter` only means it is being typed (footer cursor `▏`). `Enter` commits
  and returns to Normal with the query kept, `Esc` while typing clears it, `/` reopens it.
  Every column title reads `(visible/total)` while a query is live.
- **`Esc` closes one thing per press**, in order: the range selection, details pane, zoom, the selected card's
  mark (see the failed writes bullet), live filter; then it is a no-op. It never quits. `h`/`l`
  focus a column in both layouts; `Tab` and `1`-`4` no longer do (see the tabs bullet).
- **My PRs has tabs, one per `[[prs.tab]]`.** A tab is a named search; with none,
  `[prs].query` is the single tab and nothing about the column changes. `[ui.keys] next_tab`
  and `previous_tab` (default `tab`, `shift-tab`) cycle the tabs of the focused column, and
  `1`-`9` pick one; in a column with one tab, past the last tab or on the active one they do
  nothing and send nothing. The digits are built in. `keymap::pressed` matches a configured
  `config::Key`; `config::Key::parse` refuses any key conveyor already uses, naming what it
  does, so a rebind never shadows `S`, and `ctrl-i`, `ctrl-m`, `ctrl-j`, `ctrl-h` and `ctrl-[`,
  which terminals send as `Tab`, `Enter`, `Backspace` and `Esc`, so the binding would never
  fire. A chord is `ctrl-a` to `ctrl-z` only (crossterm reads other chords as other keys), and
  a blank key or tab name is refused, since the help and the bar could not show it. While the filter is typed, `Tab`/`Shift-Tab` and control chords do nothing and a
  character (a digit, `]`) is typed into the query. `PrsStage` holds one `Column` per tab
  and the active index; `listing()` is the active tab, so everything that reads the focused
  column reads it. Each tab keeps its own rows, selection, scroll, error and fetch time. A
  switch clears the filter (`App.query`, on every column) and keeps the row selected on both
  tabs (`Column::clear_filter`), resets the panes' scroll, and sends
  `Request::Refresh(Stage::Prs, tab)`. **Every refresh names a tab and every result carries
  one**: `App::refresh_request` asks for the active tab, `Input::Fetching(stage, tab)` and
  `Input::Data(stage, tab, …)` land in that tab (`StageView::listing_in_mut`), never in the one
  active when they arrive. **Marks span the tabs**: `StageView::holds` asks every tab, so a mark
  is pruned only once no tab's last rows hold its row, and a write that fails after a switch
  still marks; the title's `!N` counts the active tab's rows. The busy spinner is per row key,
  so it shows on every tab that lists the row. The merge wait (`merge_landing`) keeps the tab
  active at the merge and ends on the first fetch of that tab that started after the merge: a
  fetch of another tab leaves the merged tab's cards as old as they were, so `u` and `t` stay
  refused there. **Every tab is fetched in the background** while `[prs] background_tabs` is on
  (the default): the fetcher sweeps all tabs at start and every `refresh_secs`, the tab last
  asked for first, then the rest in config order, and a sweep fetch of the merged tab ends the
  merge wait like any other. A hidden tab's error stays in that tab. The footer spinner reads
  the active tab only, so a hidden tab's fetch does not spin it. With the key off only the
  active tab is fetched, and the other tabs keep their last rows until you switch back.
- **My PRs loads one more page at the end of its list** (#259, `plans/phase-100-prs-paging.md`
  holds the states). `j`/`↓` or `G` ending on the last visible row asks for one, as
  `Request::MorePrs(tab)`, when no filter is on, the tab's last result said more exist and no ask
  of that tab waits (`PrsStage::ask_more`). The ask waits until a result that read more pages than
  when it was sent lands, a result says no more exist, or the tab's fetch fails; staying on the
  row asks nothing. `main` hands it to `refresh::Pages`, which keeps per tab the pages loaded
  and the pages wanted beside the fetcher: `ask` raises wanted by one only while the two are
  equal, and only then is `Ask::Once(tab)` sent, so a burst or a second ask costs no second fetch
  and the interval does not move. Every fetch reads wanted pages, so a refresh keeps every page
  loaded. A later page that fails delivers the pages that loaded with the error (#262): the
  column keeps the old rows it did not get back whose `PullRequest::page` is the last page read
  or later, since a row of the last page read can have been pushed onto the failed one
  (`Column::receive_keeping`; one missing from an earlier page goes), so the list and the
  selection stay and only the error shows, and `Pages` keeps its count, so the next refresh reads every page again; a failed read
  that asked for a new page, or a first page that fails, puts wanted back. Either way the next
  move asks again, and `PrsStage` keeps counting the kept pages, so that ask waits for the page
  after them. Each tab
  keeps its pages for the session. New rows join their group by `Row::ORDER`. A page the user
  asked for selects the first row it added in on-screen order while the row asked from is still
  selected (`Paging::user`; `j` or `G` back onto the last row while the ask waits names it again), since the rows
  it adds can sort above the row the move ended on; a refresh or a page a watch asked for keeps
  the selection.
- **Merge queue has tabs, one per `[[repo]]`,** in config order, named by the short repo name;
  no `[[repo]]` is one tab, the current directory's repository. Same keys and per-tab state as
  My PRs (`QueueStage` holds a `Column` and a `repo` per tab); the queue fetcher fetches
  `config.repo[tab]` on the first `[[repo]]`'s `refresh_secs`. The title names the active
  tab's repository. A write's follow-up refresh asks for the queue's active tab only. A
  repository without a merge queue (`Queue::absent`, from `mergeQueue: null`) keeps its tab:
  `QueueTab::absent` drops its rows, and a later failure leaves it set, like any last rows.
- **Merge queue and Main builds share one active repository.** `BuildsStage` holds a `BuildsTab`
  (`column`, `repo`, `branch`) per `[[repo]]` and the same tab names; `Stage::tab_group` pairs
  the two, so the tab keys in either column call `select_tab` on both and return
  `Action::RefreshEach` for the queue's new tab, then the builds', since the queue fetcher only
  fetches the tab last asked for. `refresh::spawn_each` runs one builds fetcher per repository,
  each on that `[[repo]]`'s `refresh_secs`, all in the background; `r` asks for the active tab,
  `R` refreshes every stage, a rerun's follow-up asks for the tab it started on. A switch clears the filter of the tab
  left and the tab shown with `Column::clear_filter`, so each keeps its selected build. A
  result ages the runs of its own tab (`StageView::runs_in`), the queue's too, while jobs are
  still asked for the shown tab's runs only. Deployed reads the builds of the repository its
  shown tab deploys (`Context::deploy_builds`: the `[[repo]]` entry holding that
  `[[repo.deploy]]`, found by identity, so a repeated `[[repo]]` of the same name reads its own
  builds tab; else the first tab), whatever the queue shows.
- **Deployed has one tab per deploy, switched on its own.** `DeployedStage` holds a
  `DeployedTab` (`column`, `system`) per `[[repo.deploy]]` of every `[[repo]]`, in the order
  `Config::deploys` gives, the one source of that order; the tab is named by its `system`.
  Deployed is in no tab group, so its tab keys move neither the queue nor Main builds. One
  fetcher per deploy runs in the background on that deploy's `refresh_secs`
  (`refresh::spawn_each`); `r` asks for the shown tab, `R` for the shown tab of every stage. A
  result, a failure and `keep_last_known` land in the tab they were fetched for. A switch clears
  the filter of the tab left and the tab shown with `Column::clear_filter`. `Context::deploy`
  is the `[[repo]]` of the shown tab, so `behind_main`, `b` and `Y` follow it.
- **Anything that belongs to a tab names it.** New or changed code that reads or writes a tab's
  state (its rows, filter, selection, a fetch and its result) carries the tab it was made for
  and lands in that tab (`listing_in_mut`), never in the one shown when it arrives; a test for
  it switches tabs between the request and its landing. A fetch and a rerun's follow-up do so.
  The shared caches are keyed by id, not by tab: jobs by run id, logs by job id. The exception
  today is the follow-up refresh of a merge, update or status change from My PRs, and the `FOLLOW_UP`
  (10 s) refresh `follow_up_prs` sets: they call `refresh_request`, which asks for the tab
  active when the write's result arrives, or, for the timer, when it fires. A status change sent
  from the Merge queue refreshes the queue tab it was sent from (`Write::tab`, returned by
  `receive_status`). A switch clears a filter with `clear_filter`, which keeps the selected row:
  `set_filter(None)` keeps the filtered index and so selects another row.
- **`H` shows the merge queue's health, read-only** (`src/app/health.rs`, #157). Only from the
  Merge queue column (elsewhere the footer says `H opens from the Merge queue column`), for the
  shown tab's repository: the queue's answer, else the configured `[[repo]]` name, else `the
  merge queue has not loaded yet`; a struck tab says `<repo> has no merge queue`. It opens
  `Mode::Health(HealthView)` on today; `←/→` move between today, this week, this month, the
  last 3 months, this year and last year and stop at the ends, `h/l` select a bar once the period is read (the first press selects the bar holding now, `l`
  never passes it), `t` switches the bars between kicks and the kick rate (each opening starts on
  kicks; a period change keeps it), `b` opens the pull request whose add in the bar or the period was kicked, the latest add (`no pull request
  was kicked then`), `r` reads the period again (nothing while it is reading), `R` asks `y/n: re-read <period> from GitHub, dropping its cached months?` in place of the hint (nothing while it is reading; `HealthView::asking`), `y` sends `Request::RereadHealth` and any other key only cancels; every read through `read_health` (a period's first read, `r`, `y`) adds one to its key in `App::health_asked` (`HealthAsked`), which stops a month write of that key in flight, while the re-ask after `News::Abandoned` does not, `Esc` clears the
  bar while one shows and then closes, `q` closes and never quits; other keys do nothing. A reading is keyed by
  `HealthKey` (repository, period, period start) in `App::health` and kept until that period
  starts again, so reopening or coming back to a period sends nothing; a new day is a new key,
  and reading it drops the older readings of that repository and period. Last year's start moves
  only on 1 January, so it is read once per session unless `r`; its worker search is bounded by
  `HealthKey::until`. Only the latest read asked for runs: every request writes its key to
  `App::health_latest` before it is sent, so moving through several unread periods reads only
  the last, while glancing at a period already read, closing the popup or reopening it asks
  nothing and leaves the read in flight to finish; coming back to a period still reading makes
  it the latest again, so the newer request queued behind it is skipped. A reading the worker abandons
  (`News::Abandoned`) is dropped, or asked again when its period is the one on screen, so coming
  back reads it again. One `health worker` (`worker::spawn_reporting`) reads one key at a time
  and sends `Input::Health(key, News::Progress(Progress { done, total, waiting }))` per change
  (`waiting` while the reading waits out the rate limit), then `News::Read`; each
  lands under its own key, so a period left while it reads still fills unless a newer read was
  asked for. A reading made on an earlier local day says the day (`read at Mon Nov 30 09:14`). `App::health_bar` clamps the
  bar to the one holding now at the step of `App::health_plot`, the plot width the last draw
  wrote (as `details_page` is), so a popup that narrows keeps its bar on the chart.
- **`L` is read-only, and the log has a pane of its own.** It asks `gh run view <run> --job
  <job> --log-failed` for the first failed job of the selected run (Main builds or Merge
  queue), keeps the last `LOG_TAIL` lines per job id in `App.logs`, and toggles `App.log_open`.
  While open, the details area splits in two: details left, `log: <job> · <step>` right,
  scrolled to its last line (`log_scroll = u16::MAX` means "the end", clamped at draw like
  the details), and `Ctrl-d`/`Ctrl-u` move the log pane instead of the details while the pane
  is open. `reset_scroll` puts both panes back at rest on every selection move, focus change,
  refresh, `d` and `Esc`; a log arriving for a run that is not selected does not move the one
  on screen. v0.13.0
  appended the log under the job list, where a 37-job run hid it below the fold: never put
  the thing a key opens where the user has to scroll to find it. No failed job known yet →
  footer notice, no request.
- **`S` is the one write key.** It opens `Mode::Manage(Menu)`: a popup titled `Manage #N`
  (My PRs; `Manage infra#N`, the short repository name, while the active tab lists more than one
  repository, its filter ignored, and the full `owner/name` when two of those repositories share
  a short name: `PrsStage::label`), `Manage #N` (Merge queue), `Manage run N` (Main builds) or `Manage <env>` (Deployed) with one `Offer` per action, `key  label`, built by
  `App::menu` from the rows on screen. An offer that does not apply keeps its line, dim, with the
  reason after a `·` (`m  merge · #12 is a draft`), and its letter does nothing, so the popup
  explains itself instead of hiding actions. Any key that is not an offer closes it (`nothing
  changed`), `q` included; `q` never quits from the popup. Letters (`m u f t a e x v i w`) avoid every
  Normal-mode key, so a press from habit closes the popup instead of writing. There are four
  exceptions, all because they write nothing to GitHub (`g`, the memory chart, below): `c` (the changelog key in Normal mode) checks the
  pull request out, undone with `git switch -` (in Deployed it copies the missing merges),
  `k` (move up in Normal mode) opens k9s, and `l` (focus right) logs in to Teleport in Deployed.
  Keep any new letter that writes to GitHub off the Normal-mode keys. `S` refuses with a
  footer notice while the focused column's last refresh failed (the rows it would judge by are
  older than they look; in My PRs, after a later page failed, only on the rows that result kept,
  `Paging::kept`, since a page that keeps failing would otherwise refuse every row for good), on the selected row while a write started on it is in flight (the
  footer repeats that write's progress line, `marking #N ready…`; a write on a pull request
  holds it busy in both My PRs and the Merge queue, `Stage::pull_group`, and both cards show
  its word), and with no row selected (`nothing selected`). Every other row opens the popup, so several
  pull requests can each have a write running. `App::writes` holds one `Write` per write in
  flight (`src/app/actions/writes.rs`): the row key it was started on (`subject`), the stage,
  the tab it was started in and the kind, which owns the footer `progress` and the card `word`; each result removes its
  own entry, a pull request result by its target's key and kind, a rerun by its run ids. Each kind still
  has one worker thread in `main`, so two writes of the same kind run one after the other, each
  row busy until its own answer. A worker catches a panic around one request
  (`crash::catch`) and answers that request with `crashed: <msg>` as its failure
  (`worker::Task::crashed`: the card mark for a write, every run of a rerun, the jobs or log
  pane), then takes the next request. A pull request's row key is its repository and number together
  (`column::pull_key`), so the same number in two repositories is two rows: its own selection,
  busy spinner, mark and merge wait. `X`, `M` and `U` were removed in v0.21.0; `S` replaced them.
  A letter re-derives the menu: another row selected (`Menu::subject`, its row key; not the
  title, which can gain a repository name on a refresh) or a different offer
  under the letter says `the pull request changed; press S again` (`the run changed` in Main
  builds), and an offer that turned into a refusal says its reason. A refresh that lands while
  the popup is open does not redraw its offers: a dim offer that became possible stays dim until
  `S` is pressed again (nothing is sent either way). **Only sensitive actions
  ask `y` second**: merge (`m`), enabling auto-merge (`a` while off: on a merge-queue repo it
  enqueues, which is a merge), close (`x`), approve (`v`), watch (`w`, it reruns, updates a behind branch and merges) and a rebase update (`u` with `prs.update_method =
  "rebase"`, a force-push) and a Deployed sync (`u`, it deploys to a shared environment) go to the confirm dialog; the rest act on the letter, since the popup
  already was the confirmation and each is cheap to undo. Offers per stage:
  - My PRs: `m` merge (`add to merge queue` on a merge-queue base), `u` update/rebase branch, `f` rerun failed jobs (`(k runs)` when more
    than one), `t` mark ready / convert to draft, `a` enable/disable auto-merge, `e` leave the
    merge queue, `c` check out locally, `x` close PR, `v` approve, `w` watch / unwatch (below). Main builds: `f` only.
    Deployed: `k`, `l` log in to Teleport, `u` sync, `c` copy missing and `g` memory (below).
  - Merge queue: `e` remove from the merge queue (`StatusChange::Dequeue`) and `i` move to the
    front (`StatusChange::Enqueue { jump: true }`: `enqueuePullRequest` with `jump: true` and the
    head as `expectedHeadOid`), both asking `y`: the pull request may be someone else's, and a
    jump rebuilds every merge group behind it, so their checks restart (the dialog says so
    below the question, wrapped whole). A
    queue row's key is `pull_key(repo, number)` (`QueueEntry::repo`, set per tab on receive), the
    same key as the pull request on a My PRs row, so its writes, marks and busy word are its own
    per repository. Refused in the popup: `#N is being merged` (`Locked`, both), `GitHub sent no
    id for #N` (no node id or head oid in the answer, both), `already at the front` (position 1)
    and `already jumping the queue` (`jump` set) for `i`. Any role may try: a refusal from GitHub
    (the "Jump the merge queue" permission) becomes the card's failure mark. Whether GitHub
    moves an entry already queued or refuses it is unverified
    (`plans/phase-76-queue-actions.md`). `reconfirm` compares the popup's subject (the row key),
    not its title. A success refreshes My PRs and, once, the queue tab it was sent from
    (`Request::RefreshOnce`): the queue keeps watching the tab on screen. A removal sent from
    the queue says `remove` (`removing #N from the merge queue…`, `#N removed from the merge
    queue`, `! remove from the merge queue failed`), as its offer does; from My PRs it still says
    `leave` (`Write::removes`). A jump says `asking
    GitHub to move #N to the front…` and `asked GitHub to move #N to the front`, since GitHub
    may accept it without moving the entry, and does not set `merge_landing` (the pull request
    was queued already, so `u` keeps the queued refusal). `i` is not `j`: `j` is a Normal-mode key.
  - **`t`, `a`, `e`, `x`, `v` change the status.** `Request::ChangeStatus(StatusTarget)` carries a
    `StatusChange`; `CliGh::status_args` runs `gh pr ready <N> -R <repo> [--undo]` and `gh pr
    close <N> -R <repo>`, and GraphQL mutations by the pull request's node `id` for the rest:
    `enablePullRequestAutoMerge` (with the merge method `m` uses and the head as `expectedHeadOid`),
    `disablePullRequestAutoMerge`, `dequeuePullRequest` and `addPullRequestReview` (`event:
    APPROVE`, the head as `commitOID`). **Never `gh pr merge --auto` or
    `--disable-auto`** (gh v2.103.3 source): `--auto` merges at once when the merge state is
    `CLEAN`, `HAS_HOOKS` or `UNSTABLE`, which would merge without the `y` a merge asks for, and
    `--disable-auto` exits 0 without disabling anything on a pull request that just joined the
    queue. A queued pull request cannot become a draft, and neither can one whose merge just
    landed (that pull request is in `merge_landing`), since it may be queued already. `a` follows GitHub, not a guess: `viewerCanDisableAutoMerge` offers
    disable, else `viewerCanEnableAutoMerge` offers enable, else it is refused (`GitHub does not
    allow it for #N`: a draft, or the repository has auto-merge off). On a merge-queue repo,
    enabling auto-merge enqueues (gh), so a success sets `merge_landing` like a merge. The card's
    meta line reads `auto-merge` while `autoMergeRequest` is set, before the branch name, which
    `meta()` would otherwise cut it behind on a narrow card. `Input::StatusChanged` puts
    `#N converted to draft` (etc.) or `#N: <gh error>` in the footer; a success refreshes My PRs
    (and the queue, except after `mark ready` and `approve`) and sets `App::follow_up`. No reopen: the default `prs.query`
    is `is:open`, so a closed pull request leaves the column on the next refresh.
  - **`v` approves someone else's pull request.** It is dim on the viewer's own (`you opened
    #N`, from `viewerDidAuthor`) and on one the viewer approved at the current head (`you
    already approved #N`, from `viewerLatestReview` in state `APPROVED` and its commit), and
    offered on every other row, drafts and queued ones included: GitHub's refusal lands as the
    failure mark. The review is pinned to the head the card showed (`commitOID`), never `gh pr
    review --approve`, which sends none and approves whatever the head is when the call lands: a
    push after `y` leaves the approval on the commit the user confirmed, and `v` is offered again
    after the refresh. `viewerLatestReview` is the latest review of any state, so a comment
    after an approval at the same head offers `v` again (a second approval is a harmless
    duplicate), and a pending review makes GitHub refuse with its own message, which lands as the
    failure mark; both are accepted. The card adds nothing:
    it shows `reviewDecision` after the refresh, which stays empty on a repository without
    required reviews.
- **`J`/`K` select a range in My PRs, and `S` acts on all of it** (#300,
  `plans/phase-114-batch-actions.md`). The selection (`src/app/selection.rs`) is an anchor and
  the keys from it to the cursor in the active tab's visible order, kept by key so a pull request
  gone after a refresh just drops out; `j`/`k`/`g`/`G`, `h`/`l`, a tab switch, any filter change
  and a page that lands and moves the cursor to another row clear it, and `J`/`K` do nothing in other columns. `J` onto the last loaded row asks for no page (#302),
  so the cursor stays on the range; `j` or `G` loads it, and a page asked for before a `J`/`K`
  lands without moving the cursor. A result that leaves a row inside the range unselected (a new row
  sorting into it) clears the range, so a batch never acts on a row the user did not pass over. With 2 or more selected, `S` opens
  `Mode::Batch` (`src/app/actions/batch.rs`): `m u f a v t x`, each counting the pull requests
  whose own offer for that letter is Ok and is the batch's intent, so the batch reuses each
  pull request's rules instead of copying them. A letter with any eligible pull request asks once
  (`merge 2 PRs? y/n`), since every single write confirms too, and keeps the choices it counted;
  `y` sends a write only where the recomputed offer equals the kept one (head included), skips
  the rest as `#N changed`, their reason or busy. Each reply records its outcome in `Batch` (a
  failure mark can be dismissed before the end), a timed-out one as `unsure`, and the last
  one writes the notice and clears the selection only if it is still the one the batch started
  from. `S` refuses a second batch while one runs, or its summary would be lost.
- **`w` watches a pull request** (`src/app/actions/watch.rs`, #164, `plans/phase-83-watch.md`
  holds every state). `App::watches` holds one `Watch` per pull request, in memory, keyed by the
  row key, pinned to the head and the My PRs tab it started on; only that tab's results judge it
  (`judge_watches` after `receive`), since another tab's query may not hold it. Failed runs are
  rerun through the same `WriteKind::Rerun` write `f` sends (`start_write_in`, with the watch's
  stage and tab, not the focus), one retry per rerun, at most `prs.watch_retries`, and only
  once nothing runs, so one retry covers every failed run; a failed check whose run is not
  concluded, or under a newer run still running, counts as running. A check awaiting an
  approval (`Check::awaiting_approval`) does not, nor does a failed check whose run only such a
  check holds open (`Check::run_awaits_approval`): GitHub cannot rerun that run, so with nothing
  else to rerun the watch waits, and ends with the mark `a failed run waits for an approval`
  once the run has been held for 30 minutes (`HELD_FOR`, `Watch::held_since`, cleared by any
  other verdict), since `WAITING` is also a wait timer or a rule an app clears (#198,
  `plans/phase-99-watch-gaps.md` holds the states). It waits while any write on
  the row is in flight and for `FOLLOW_UP` after any rerun on the row answered (one sent by hand
  too), since the first refresh after a rerun often still lacks its checks. While a write runs
  on a watched row, `S` offers `w  unwatch` alone, so a watch can always be stopped; likewise, while a write (a sync) runs on a Deployed row, `S` offers an enabled `g  memory` alone, since the chart writes nothing and a sync is when it is wanted. A popup letter and a confirm `y` are refused with the busy line while any write runs on their row (unwatch and memory excepted), and the watch starts no write while the popup or the dialog is open on its row, so a background write never runs beside the user's. A push, a merge, a close or leaving the tab ends it with a
  footer line; conflicts, changes requested, a spent budget and a failure with nothing to
  rerun also mark the card (`action` `watch`); a failed rerun keeps its own mark. Requests the
  app makes on its own go through `App::outbox`, which `run()` drains after every input. With
  `background_tabs` off, a watch whose tab is not on screen asks `RefreshOnce` for it every
  `refresh_secs` from the tick, so a watch never stalls.
  **A watch merges** (#165, `plans/phase-86-watch-merge.md` holds every state it adds) by
  conveyor's own writes, never through GitHub's auto-merge (#197: auto-merge added states and
  nothing else); `y` sends nothing and `a` stays for use by hand; the dialog says what the watch
  will do below the question. Green and mergeable (`CLEAN`,
  `HAS_HOOKS`, `UNSTABLE`, and on a merge-queue base `BEHIND` with `reviewDecision` `APPROVED`
  or empty, since the queue does not need the branch up to date, #172; a refused enqueue of it
  ends the watch with `it could not be added to the merge queue: <GitHub's words>`, the first
  line without gh's `gh: `, since `BEHIND` can hide other requirements; a failure that is not a
  refusal, an offline or signed-out `gh` or a crash, reads only the generic line), it sends
  `m`'s write pinned to the watched head: `Request::Merge`, or
  `StatusChange::Enqueue` where `isMergeQueueEnabled` whatever auto-merge reads; with auto-merge
  already on and no merge queue it waits for GitHub to merge. **Behind on a base without a merge
  queue** (`BEHIND`, review `APPROVED` or empty) it sends `u`'s `WriteKind::Update` with the
  merge method (not pinned to a head: `gh pr update-branch` takes none), before any rerun of a failed check since the update restarts the checks, one
  retry each, an `already up-to-date` answer included (#216, `plans/unphased.md` holds the
  states; the update half is `src/app/actions/watch/update.rs`). With `prs.update_method =
  "rebase"` it never force-pushes and ends with the mark `behind its base; update the branch`;
  no retry left ends with `behind its base; <the retries reason>`. Every answer to an update on
  the row (its own or `u` by hand) quiets it for `FOLLOW_UP`, and `Updated` or a timeout asks
  `RefreshOnce` for a hidden watch tab. `Watch::follow` moves the pin only to a head the
  watch's own update created (#242): a new head after a `u` by hand, with either update method,
  ends the watch with `new commits were pushed` as before #216, so the dialog's rebase line
  stays true. After its own `Updated` or timeout on the pinned head it holds every write and
  adopts the next new head until the first result on the pinned head that comes a minute or
  more after the answer (`LANDS_WITHIN`; it did not land, or GitHub failed it after answering),
  so the window can last a refresh interval or longer, then judges as usual; an `already
  up-to-date` answer reopens it only for its own update. While its own update runs any new head
  is adopted at once, and the later answer, no longer for the pinned head, pins nothing, so a
  push after it still ends the watch. A head it moved to gets no write until a minute after the
  move, and two minutes while it shows no check (`NO_CHECKS_AFTER`, a repository without
  checks), so a fast bot status does not open the merge before CI queues, unless CI takes
  longer than that (`docs/known-limits.md`).
  `already up-to-date` for the pinned head sends no update on it until a result after
  `FOLLOW_UP` reads a known state other than `BEHIND` (`UNKNOWN` is GitHub recomputing) or two
  such results still read `BEHIND`, since GitHub's merge state can lag and the base can move
  again; after an earlier `Updated` or timeout on that head it also waits for the late new head
  and adopts it, since the answer shows that update landed. Conflicts end it with the update's own mark (`has conflicts with
  its base`), any other refusal with `its update failed`. Merged by any route ends it with `#N merged` and no mark: a pull request gone from its tab
  (the default query is `is:open`) gets one `Request::PrState` read (`Watch::left`), and
  `MERGED` ends it so, `CLOSED`, `OPEN` or a second failed read with `it left My PRs` (a first
  failure asks again on the next result; `Watch::failed_reads` starts over when the row is back;
  a gone row always reads first, so a merge ends the watch even while a page fails; an `OPEN`
  read while its tab has more pages unread asks for the next page (`PrsStage::ask_more_in`, the
  path of a move onto the last row, none while a page failed) and reads again on the next result
  still without the row, until the row is back or no page is left, or a second `OPEN` read with
  a failed page (`Watch::failed_walks`, reset when the row is back) ends it with `its page of My
  PRs keeps failing`, since the pull request may still be open there (#263). A row kept from a
  page the last result did not bring back is stale, so the watch, `follow_heads` included, skips
  the rows `PrsStage` kept (`PrsStage::read_in`), and neither judges nor counts a kept row as gone
  (`Verdict::Kept`, `Watch::kept`): it reads the state on every such result, with no two-misses
  wait and no page walk; `MERGED` and `CLOSED` end it as above, while `OPEN` and a failed read
  wait for the page to read again, since the row is still on screen (#263). On a tab of several pages it
  reads only once the row is missing from two results in a row (`Watch::missed`), since a row
  closing between two page reads shifts the next page past one row;
  an unknown state and a crashed read, `worker::PrStateAsk`, are failed reads). With its own write
  in flight (`Watch::sent`) a read answering `CLOSED` or `OPEN`, or failing, waits for that write's answer. A result reading merged while its own merge is in
  flight keeps `#N merged` when that merge answers (`Watch::merged`). It keeps
  watching a queued pull request. History is not news: `Watch::seen` is the last queue event
  (`PullRequest::queue_event`) at `y`, and only a different one, on a queue base, is news: a
  kick (`failed_checks`) is re-added, any other removal ends the watch; conveyor's clock is never
  compared with GitHub's. An enqueue that lands (or is refused as already queued) moves `seen` to
  the event it answered (`Watch::answering`) and sets `Watch::landed` to two: until a new queue
  event, up to two refreshes that do not show it queued wait instead of sending again
  (`Verdict::Landing`), and the third resends, so an entry that never shows cannot hold the
  watch forever; a timed-out enqueue did not land, so it is sent again at once. One budget: the first merge or enqueue is free, every later write
  (rerun, update, re-add, resend after a timeout) spends a retry of `prs.watch_retries`.
  `Watch::sent` is the write it waits on; `watched_write_landed` hears its answer from
  `receive_merged` and `receive_status` (`watched_update_landed` from `receive_branch_update`):
  refused ends it (the write's mark stays) except an enqueue already queued, which counts as
  success, and a merge or enqueue refused with "pull request is already merged", which lands the
  row (and the watch's own tab when it is hidden, so `u` and `t` wait there too), refreshes its
  tab and ends it with `#N merged` and no mark (all matched without a ` (<path>)` suffix per
  error, letters, digits, `_` and `.` before the end of a line or a `,`, since
  `(enqueuePullRequest)` holds "queue"; other parentheses are kept). `gh api graphql`, which
  sends the enqueue, writes `gh: <message>` and each further error on a line of its own, with no
  suffix (`tests/fixtures/enqueue-refused-no-queue.txt`); the suffix is the shape of `gh pr`. The merge going through
  ends it with `#N merged by its watch` (`gh pr merge` on a pull request it reads as merged
  exits 0, gh v2.103.3 source). It waits while its row is in `merge_landing`, which for a watch
  on a hidden tab also needs a fetch of that tab. Unwatch acts on the row's key alone, busy or
  not, and says so only when it removed a watch.
- **`c` checks the pull request out locally.** It acts on the letter and sends
  `Request::Checkout(CheckoutTarget)`: the number, the repo and `dir`, the first `path` among
  the `[[repo]]` entries whose name matches the pull request's repository (ASCII case
  ignored), else `None` for the directory conveyor was started in. The worker expands a leading
  `~` from `HOME` (`config::expand_home`) and calls `CliGh::checkout`, which runs two commands
  in that directory: `git remote -v`, then `gh pr checkout <N> -R <repo>`.
  **The remotes are the guard, not `-R`.** Checked on gh v2.103.3: inside a clone of another
  repository `gh pr checkout 1 -R <other>` exits 0, fetches `refs/pull/1/head` from the other
  repository into this clone and switches to it. So the checkout only runs when some remote's
  URL ends in `<owner>/<repo>` (with or without `.git`, ASCII case ignored, any host);
  otherwise, and where there is no repository at all, nothing is fetched and the footer reads
  `<dir> is not a clone of <repo>`, or `conveyor does not run in a clone of <repo>; set
  \`path\` under its [[repo]]`. The first cut asked `gh repo view` instead; review found it
  names the upstream of a fork cloned with `gh repo clone`, so a fork was refused for its own
  pull requests, and it cost a network call. Any remote counts, so a fork with an `upstream`
  remote works for both repositories. A configured path that is not a directory is named (a
  failed spawn would otherwise read as `git not found on PATH`). **The host is not compared,
  on purpose**: only the last two segments of the URL are, so a remote on another host with
  the same `<owner>/<repo>` passes. Comparing hosts would refuse every clone reached through
  an ssh alias (`github-work:<owner>/<repo>`), which is common, to stop a clone of one
  repository that also carries a same-named remote from another host, which is not. For the
  same reason a fork cloned with plain `git clone` (no `upstream` remote) is refused for a
  pull request opened against the upstream: add the remote. The refusal matches git's English
  `not a git repository`; under a localised git it still refuses, with git's own line. **The offer is never dim**: the popup
  is built from the rows on screen and runs nothing, so the refusal lands in the footer.
  `git` is the one program besides `gh` that `CliGh` spawns: under the same spawn lock, with a
  null stdin, logged as `git`. The checkout runs with `GIT_TERMINAL_PROMPT=0`, so an https
  remote without credentials fails instead of prompting under the TUI. Known and left: the
  checkout is the one `gh` call without a deadline; an ssh remote whose key needs a passphrase
  and has no agent prompts on `/dev/tty`, and a fetch that stalls keeps `S` refused
  (`checking out #N…`) until it ends;
  `GIT_SSH_COMMAND` is not set because it would override the user's own ssh command. A failed
  checkout shows git's own reason, the first stderr line starting with `fatal: ` or `error: `
  (`gits_reason`), else gh's last line, not gh's trailing `failed to run git: exit status N`
  nor the fetch progress above it: a dirty tree reads `error: Your local changes to the
  following files would be overwritten by checkout:`, a branch open in another worktree
  `fatal: '<branch>' is already checked out at '<dir>'`. Nothing more is done about either; the
  user asked for the message only. The message can understate what happened: gh switches to
  an existing local branch before `git merge --ff-only`, so `fatal: Not possible to
  fast-forward` means HEAD did move (read in gh's source, not reproduced). `Input::CheckedOut`
  puts `#N checked out in <path as configured>` (or `in the current directory`) or `#N:
  <reason>` in the footer and refreshes nothing, since a checkout changes nothing on GitHub.
  `S` stays refused on that pull request while it runs. The e2e test puts a `git` shim next to the
  `gh` one and logs `pr checkout …` argv with its working directory.
- **`k` opens k9s on the environment's pods.** It acts on the letter (no confirm: opening k9s
  writes nothing) and returns `Action::HandOver(Handoff::K9s(K9sTarget))` with the row's `context` and `namespace`,
  copied from `[[repo.deploy.env]]` by the fetch, so a row whose kubectl failed still offers it.
  `run()` calls `Opener::hand_over`, not a worker, because it owns the terminal. `SystemOpener::hand_over`
  stops the terminal events thread (`events::suspend`, joined, crossterm's pending events
  drained), ignores SIGINT and SIGQUIT until it is back in raw mode, leaves the alternate screen
  for a moment to read where the shell's cursor is now (`open::peek_at_the_shell`), draws the splash
  (`Opening k9s on <env>`, then `<context> / <namespace>`), leaves raw mode only and keeps the
  alternate screen, so the splash stays up until k9s draws its own (`open::make_way_for_k9s`; when
  the cursor query got no answer it leaves the alternate screen instead and shows no splash, so
  k9s's own switch saves the shell's cursor, #181), saves the mode of `/dev/tty`
  with `stty -g`, runs
  `k9s [--context C] [--namespace NS] --command pods` (an empty value leaves its flag to the
  kubeconfig) under `sources::spawning()` with stdin, stdout and stderr inherited, puts the saved
  mode back, enters raw mode; when k9s exited non-zero, `open::hold_after` drops the keys
  already typed, writes `k9s exited with <code>: press any key to go back` after k9s's output, waits
  for one key press and clears that line, so the reason k9s wrote stays readable (redirecting k9s's
  stderr would hide the prompts of the credential helpers and plugins it starts; a signal exit is
  not held, since it is usually the user's own Ctrl-C); then it moves the cursor to the shell's (k9s's own switch overwrites the position the terminal
  saved) and enters the alternate screen (k9s
  left it as it quit, or never entered it) through crossterm (not `ratatui::init()`, which stacks a terminal-restoring
  panic hook), drains crossterm's pending events again (keys left in the tty as k9s quit), and
  starts a fresh events thread, which sends `Input::Resumed` first. When the terminal was left (`Handover::left`),
  `run()` clears it and drops every key until `Resumed`, so no key typed for k9s reaches
  conveyor. Footer: `k9s not found on PATH`, `k9s exited with <code> (see its log: k9s info)`, `k9s stopped by a signal`;
  `DemoOpener` refuses with `demo: <program> is not run` and never leaves the terminal. Why each step:
  `plans/phase-78-k9s.md` and `plans/phase-87-k9s-splash.md`.
- **`l` logs in to Teleport again** (`plans/phase-103-tsh-login.md` holds the states). Offered on
  every Deployed row (`login_offer`), it acts on the letter like `k` and returns
  `Action::HandOver(Handoff::TshLogin(TshTarget))` with the row's `teleport`
  (`model::kubeconfig::Teleport`: every fetch sets it on a row whose context is a tsh one, see
  `src/sources/AGENTS.md`); a row without one is dim with `not a Teleport context`.
  `SystemOpener::hand_over` runs the `tsh` the kubeconfig's exec names (an absolute path kept as
  written) as `kube login <kube cluster> [--proxy=<proxy>] [--cluster=<teleport cluster>]
  [--insecure]` with the exec's `env` set, so the login reaches the proxy, the leaf cluster, the
  profile home and the TLS setting the context uses; the card's hint stays short.
  It runs as k9s does, with one difference: tsh draws no screen of its own, so conveyor reads no
  shell cursor and draws no splash, it leaves the alternate screen and shows the cursor
  (`open::make_way_for_tsh`; ratatui hid it, and both screens share it) so tsh's prompts show
  one; a nonzero exit is held the same way (`tsh exited with <code>: press any key to go back`).
  **The login switches kubectl's current-context**, which an environment with an empty `context`
  follows, so `open::keeping_context` reads it with `kubectl config current-context` before and
  after and, when it changed, puts it back with `kubectl config use-context` (`KubeContext`); a
  failure to do so reads `could not switch kubectl back to <context>: <reason>`, after tsh's own
  failure when both fail. A current-context that cannot be read first is left as tsh leaves it.
  **The Deployed reads wait while tsh has the terminal**: `run()` holds `sources::kube::hold()`
  around the handover, and `DeploySource::fetch` waits while it is held, since an expired
  session's kubectl starts the `tsh kube credentials` exec, which can open more browser logins
  beside the user's; a fetch already reading goes on. Once the terminal was left, `run()` drops
  the hold and asks for a refresh of the shown Deployed tab (`App::refresh_request`), so the rows
  read with the new session. Footer: `tsh not found on PATH`, `tsh exited with <code>`, `tsh
  stopped by a signal`; the demo `demo: tsh is not run`.
- **`g` charts an environment's memory** (`plans/phase-105-memory-chart.md` holds the states).
  Offered on every Deployed row (`memory_offer`), dim with `no [newrelic] account_id`, else `no
  newrelic_cluster for <env>`, else `no namespace for <env>` (copied from `[[repo.deploy.env]]` by the fetch, with its
  `deployment`). It acts on the letter and opens `Mode::Memory(MemoryView)`, which sends
  `Request::Memory(MemoryAsk)` to the `memory` worker. Every ask takes the next
  `App::memory_serial`; `Input::Memory` lands only while the popup shows that serial, so a result
  after `Esc`, `q` or for another environment is dropped. Each ask writes its serial to
  `App::memory_latest` (`None` once the popup closes), and `worker::read_memory` skips a queued ask
  that is no longer the latest before spawning `newrelic`, as `health_latest` does (one already
  running is not stopped, `docs/known-limits.md`). It stays offered while a sync runs on the row (above). `r` asks again unless an ask is in flight, and the first tick 30 s
  (`MEMORY_EVERY`) after the last answer or failure landed (`MemoryView::settled_at`; nothing is
  due while an ask is in flight) asks again while the popup is open (`App::memory_due`, from
  `run()`'s tick); the last answer stays on screen meanwhile. The popup opens on memory; `h` and
  `l` show the previous and next `model::memory::Resource` without wrapping (#277,
  `plans/phase-107-cpu-chart.md`): a switch drops the chart on screen and asks at once with a new
  serial, so an answer still coming for the old resource is dropped; nothing is kept per
  resource. `MemoryAsk::resource` picks the query. `d` toggles `MemoryView::timeline`, the pod
  timeline beside the chart (#280), which `h`/`l` and `r` keep and a new popup starts without.
  `Esc` and `q` close it, `q` never quits; other keys do nothing.
- **The details pane reads its pods' usage** (#282, `plans/phase-110-pod-usage.md`).
  `App::usage_needed`, run after every input like `jobs_needed`, wants the chart's own target
  (`actions::memory_target`) while the pane is open on a focused Deployed row; a new target
  replaces `App::usage` (a `UsageView`, so the old answer and its serial go) and asks at once as
  `Request::Usage(UsageAsk)`, no target clears it. Each ask takes the next `usage_serial` and
  writes it to `App::usage_latest` (`None` when the view goes), and `Input::Usage` lands only on
  the view's serial. A successful fetch of the shown Deployed tab landing (`App::usage_refreshed`
  from `run()`) makes the view due again unless an ask is in flight (a background tab's or a
  failed fetch does not, since each tab has its own fetcher and four tabs read the row four times), so it re-reads on the pane's existing refresh with one
  call per environment, and the last answer stays on screen meanwhile.
- **A Deployed card reads its environment's heat** (#283, `plans/phase-111-hot-card.md`). A
  successful fetch of any Deployed tab sends `Request::Hot(HotAsk)` for each of that tab's rows
  with a chart target (`App::hot_needed`), one per row not already in flight (`App::hot_asked`),
  so a slow New Relic never queues reads; `Input::Hot` lands in `App::hot` under its tab and row
  key, and a failure clears it. A failed fetch of a tab clears that tab's readings and drops an
  answer still in flight for it (`App::hot_failed`), so a dropped Teleport or VPN never leaves a
  stale warning. `App::hot_on` picks the facet of the row's current ReplicaSet
  (`Deployment::replica_set`: the ReplicaSet owner of the newest owned pod of the deployed sha, from
  `metadata.ownerReferences`, since Kubernetes cuts a long generated pod name; no owner, no warning).
- **`u` syncs an environment through ArgoCD** (#174, `plans/phase-88-argocd-sync.md` holds every
  state). Offered on a Deployed row with `argocd_app` (copied from `[[repo.deploy.env]]` by the
  fetch) that is `↓N` with N > 0; dim with `no argocd_app for <env>`, `can't read <env>; press r`
  while the row's last read failed, `<env> is up to date with main`, or `can't tell how far <env>
  is behind main` when its sha is neither among the loaded main builds nor counted by a compare
  (`src/sources/AGENTS.md`), since the confirm needs `N` and an unknown distance is no reason to
  deploy. It asks `sync <app> (<env>, ↓N behind main)?`,
  `y` only, re-derived through `App::reconfirm`, which compares the row key
  (`Pending::subject`), not a pull request; a `↓N` that changed under the dialog reads `main
  moved; press S again`. `y` starts
  `WriteKind::Sync` (`syncing <app>…`, the card spins and reads `syncing…`) and sends
  `Request::Sync` to the `sync` worker. `Input::Synced` puts `sync of <app> started` in the footer
  and refreshes the tab it was sent from (`RefreshOnce` when another tab is shown), or puts the
  failure's message there and marks the card (`! sync failed: …`). No answer within the
  deadline is uncertain, as for any write: `--async` may have reached the server, so the footer
  adds `; the sync may have started`, the mark reads `! may be syncing` and the tab refreshes as
  on a success (`may_have_happened`). A Deployed row's key is its
  environment and target (`deployment_key`), so the same environment name in two deploys is two
  rows: a sync on one leaves the other free. `u` is not a Normal-mode key.
- **`c` in Deployed copies the merges an environment lacks** (#183,
  `plans/phase-93-copy-missing.md`). It acts on the letter: the Main builds above the deployed
  sha (`Context::listed_behind`), one line per sha, newest first, as Markdown through
  `Opener::copy`; the header's age is `Context::missing_since`, left out when unknown, so the
  age has one source. Authors are bare names, so a paste never pings. Dim with `<env> is at
  main, nothing to copy`, `<env> is older than the last <N> builds` when a compare counted it
  (the merges it lacks are not loaded), `<env>'s build is not in Main builds`, or `Main builds is
  still loading` while that column holds no build.
- **`f` reruns failed jobs.** It reruns failed jobs with
  `gh run rerun <run> --failed -R <repo>`: in Main builds the selected run, only when it is the
  newest main build (highest `run_number`) and has settled as a failure or a cancellation.
  An older one is refused: with `cancel-in-progress` its rerun would cancel the newest build,
  and on a workflow that deploys it would put an older sha back over a newer one. In My PRs every run behind the pull request's
  failing checks whose own check suite has a conclusion (`Check::run_finished`) and while no
  newer run of the same workflow and event is still running (`Check::newer_run_running`, a
  suite with no conclusion); `PullRequest::rerunnable_runs`, from `Check::run_id`. A
  `StatusContext` or a non-Actions app has no run and is skipped. The suite, not the
  deduplicated checks, says whether a run is done: a newer run's same-name check can hide an
  older run's pending job. A newer run blocks only while it runs, because rerunning the older
  one could cancel it through a concurrency group; once it has finished it does not, so the
  `✗` a finished run keeps under a newer `labeled` run that skipped the job stays rerunnable.
  The Merge queue offers no `f`: a failed merge-group run has already dropped its pull request
  from the queue, so rerunning it merges nothing. The worker asks for every
  run even after one fails and sends one result per run in `Input::Rerun`; the footer says
  which runs failed, and the column it came from refreshes when any run went through. From My PRs it
  also sets `App::follow_up` (see the `u` bullet). A rerun keeps its run
  id, so `age_jobs` and `parse_jobs` (newest `run_attempt`) already carry the jobs over to the
  new attempt. The e2e `gh` shim appends `run rerun …` argv to `reruns.log`; keep any new write
  action behind the same shim so a test can never reach the real `gh`.
- **`m` merges a pull request, and it asks first.** It sets
  `Mode::Confirm(Pending::Merge)` and the confirm dialog asks `merge #N <title>?` (with the short repository
  before `#N` when the popup title has it). Only a bare `y`
  goes on, every other key cancels (`merge cancelled`), and the Confirm arm sits before the
  `Ctrl-d`/`Ctrl-u` arms so nothing slips past the prompt. `y` works the target out
  again through `App::reconfirm` (the same `menu()` the popup used, so a My PRs refresh that
  failed while the dialog was open refuses too) and sends `Request::Merge` only if the offer
  under `m` is still the same number, repo, title and head sha; otherwise the footer says why,
  or `the pull request changed; press S again`. `confirm_update` and `confirm_status` (close, approve, enable auto-merge, enqueue) use the
  same check. Drafts and queued pull requests are refused in the popup. The worker runs `gh pr merge <N>
  -R <repo> --<method> --match-head-commit <headRefOid>`, the method being the `merge_method`
  of the first `[[repo]]` of that name that sets one, else `prs.merge_method`; the pin refuses a head pushed
  after the card was drawn. On a merge-queue branch gh only warns that the queue sets the
  strategy and enqueues through auto-merge (checked in gh v2.103.3 source). That warning comes
  first on stderr, so `CliGh::merge` (and `change_status`) drop gh's `! ` lines from an error: the footer shows one
  line, and it used to be the warning instead of the reason. `Input::Merged` puts `merge sent for
  #N` or the error in the footer and, on success, refreshes My PRs and the queue.
  **On a merge-queue base `m` never runs `gh pr merge`.** gh enqueues through
  `enablePullRequestAutoMerge`, which GitHub refuses with `Auto merge is not allowed for this
  repository` when the repository has auto-merge off, while its own "Merge when ready" button
  sends `enqueuePullRequest` and works. So when `isMergeQueueEnabled`
  (`PullRequest::merge_queue_enabled`), the offer reads `m  add to merge queue`, keeps the
  draft and queued refusals, asks `add to the merge queue #N <title>?` (the verb first, so a long
  title cannot cut it) and sends `StatusChange::Enqueue`: `enqueuePullRequest` by node id with
  the head as `expectedHeadOid`. A pull request whose checks still run joins as
  `AWAITING_CHECKS`, as on the web. Like enabling auto-merge (`StatusChange::lands_a_merge`), a
  success sets `merge_landing`. `a` is untouched and still follows GitHub's `viewerCan*` flags.
- The confirm dialog and the `S` popup as drawn (`draw_confirm`, `draw_manage`): see `src/ui/AGENTS.md`.
- **`u` updates a pull request's branch.** The label is `update branch`, or
  `rebase branch` when `prs.update_method = "rebase"` (default `merge`). Merge acts on the
  letter; rebase force-pushes the head branch, so it asks `rebase branch of #N <title>?` first.
  The method is read when the menu is built and travels on
  `UpdateTarget`. Refused in the popup: a queued pull request (a push drops it from the queue) and a
  `mergeStateStatus` of `DIRTY` (`#N has conflicts with its base; resolve them locally`). Drafts
  are allowed. `y` re-derives the target like `m` (`the pull request changed; press S again`).
  A merge that just queued the pull request has no `queue_position`
  until the next refresh, and the push would drop it from the queue. For that reason a
  successful merge, or enabling auto-merge, adds the pull request to `App::merge_landing` and `u`
  and `t` (to draft) on that pull request are refused with `waiting for My PRs to catch up with
  #N` until a My PRs fetch that started after the merge (`Input::Fetching`) has landed; a fetch
  already in flight when the merge came back does not count. Other pull requests are not held
  back, and a refused merge leaves the list as it was. The worker runs `gh pr update-branch <N>
  -R <repo> [--rebase]`. Checked in gh v2.103.3 source: success prints `PR branch updated` or
  `PR branch already up-to-date` on stdout and exits 0; conflicts print `Cannot update PR branch
  due to conflicts` on stderr and exit 1, both when GitHub already reports the PR conflicting and
  when the update mutation hits one. `CliGh::update_branch` turns those into
  `BranchUpdate::{Updated, UpToDate, Conflicts}`, so conflicts are an outcome, not an error.
  Only `Updated` refreshes My PRs. The e2e shim logs `pr update-branch …` argv.
  **My PRs reload twice after `u`, `f` or a status change.** The first refresh, sent as the action lands, often
  beats GitHub: measured on a rerun, the rerun's Actions checks are missing from the PR query at
  +0 s (the card can read a false `✓` from the checks that are left) and back as `QUEUED` at
  +2 s. So an `Updated` branch, a rerun from My PRs that went through and a status change that
  landed also set
  `App::follow_up` to `now + FOLLOW_UP` (10 s); the first `Tick` at or after it sends one more
  refresh of My PRs' active tab (`App::refresh_request`) and clears it. A second action before then moves the due time.
  `UpToDate`, `Conflicts`, errors and a Main builds rerun schedule nothing. `app.now` moves
  on a tick, and `events::forward` sends one every 250 ms from a deadline, keys or not. Ticks
  stop while k9s runs (the events thread is suspended) and resume after `Input::Resumed`.
- **A failed write marks the card it was started from.** The footer shows only the latest
  notice, and since several writes can run at once a later result (or the key that answers a
  prompt) used to wipe a failure before anyone read it. So every `receive_*` hands the `Write`
  that `finish_write` removed to `fail`, which keeps a `Failure { stage, subject, action,
  message, at }` in `App::failures` (`src/app/actions/failures.rs`), `action` from
  `Write::action` (`mark ready`, `merge`, `update`, `check out`, `rerun`, …). What marks: any
  `Err`, `BranchUpdate::Conflicts` (`has conflicts with its base; resolve them locally`) and a
  rerun where any run failed (`run <id>: <reason>` joined with `; `, prefixed `k of n runs
  failed: ` when some went through). Already up to date, merge sent and every other success
  mark nothing. A rerun marks the row it was started on: the pull request from My PRs, the
  build from Main builds. A result for a row its column no longer holds (a refresh dropped it
  while the write was in flight) marks nothing, since no card could show or clear it; the
  footer still says it. A mark is per row key and stage, like the busy spinner. It clears
  when (1) `start_write` starts a new write on that row, (2) `Esc` is pressed with the marked
  card selected, or (3) a successful fetch of its column no longer holds the row
  (`prune_failures` after `receive`, asking `Listing::holds`, all rows, not just the filtered
  ones; a result whose later page failed holds its kept rows, so their marks stay, and prunes
  the marks of rows gone from the pages it read).
  A failed fetch and a fetch that still holds the row keep it: clearing on refresh
  would bring the lost failure back on the refresh interval. How it is drawn: see
  `src/ui/AGENTS.md`.
  **A write that timed out is uncertain, not failed** (`Failure::unanswered`, `may be merged:
  no answer in 60s` and the like): GitHub may have done it and only the answer was lost. It
  marks the card like any failure, but the mark (`! may be merged`), the footer notice
  (`#N: may be merged: no answer in 60s`) and the details pane never say "failed"
  (`src/ui/AGENTS.md`). A rerun of several runs counts the runs that failed apart from the
  ones that timed out: `N of M runs failed` and the `rerun failed:` notice only when a run did
  fail (its mark then takes that failure's kind), `! may be rerunning` when none did. It also gets what a success
  gets for safety (`may_have_happened` in `failures.rs`): a merge, an enqueue or enabling
  auto-merge sets `merge_landing`, so `u` and `t` wait for My PRs to catch up, and every such
  write sends its refresh and `App::follow_up` as a success would. A write that failed in time
  does neither. The refresh does not clear the mark (rule 3 above).
- **Deployed `b`/`Y` never dead-end.** No fetched main build for the sha → the commit page of
  the deploy repo (`Context::deploy_repo`: the `[[repo]]` of the shown Deployed tab, else the repository of `Context::deploy_builds`).
- **Only http(s) URLs reach the browser.** Check URLs (`detailsUrl`/`targetUrl`) are set by
  whatever GitHub App or CI posted the check, not by GitHub, and `open`/`xdg-open` would launch
  `file://` paths, app bundles or any custom URL scheme handler. `open::web_url` is the one
  check; `App::open` applies it (footer notice, nothing spawned) and `SystemOpener::open`
  applies it again as the last line before the spawn.
- **The demo opens nothing.** Under `--demo`, `main` passes `run()` an `open::DemoOpener`:
  `open` fails with `demo: acme/* is made up, so nothing was opened` (the footer notice), `copy`
  copies as usual, `hand_over` fails with `demo: k9s is not run` (or `tsh`). Writes fail in `Demo` itself, so they leave the usual failed-write mark.
- **Zoom.** `z` toggles `App::zoom`; `ui::draw` then renders only `app.focus` across the whole
  body and skips the column bar check, so the narrow layout is unaffected. Nothing else reads the flag.
  With the details open on a body where the four columns fit and both panes of a left-right
  split would be `min_column_width` wide, they sit right of the column (`details_percent` of
  the width) and the log of `L` stacks under them, since one wide column over a short pane left
  most of each line empty.
- **The details pane scrolls, the columns do not.** `Ctrl-d`/`Ctrl-u` move `App::details_scroll`
  by half of `details_page` (the pane's inner height, written by `draw_details`); the title
  grows `↑`/`↓` while there is more in that direction. **`draw_details` owns the clamp**
  (`details_scroll.min(overflow)` each frame), so the key handler only ever adds or subtracts:
  the geometry it reads is last frame's, which is fine because `run()` draws before every
  input, and a press with the pane closed is forgotten because `d` resets the scroll. A pane
  too short to have an inside (`height < 2`) reports `page = 0`, no overflow and no arrows,
  so a pane that shows nothing never advertises more. The scroll returns to the top on every
  selection move, focus change, `d`, and on a refresh that lands a different row under the
  selection (`App::receive` compares `selected_key` across the update).
  The keys are handled next to `Ctrl-C` but **after** the `Mode::Help` arm, so in the help pane
  they close it like every key but `j`/`k` and the arrows, which scroll it while it overflows; in Filter mode they scroll instead of typing `d`/`u`
  into the query. Because the pane scrolls, the job list is no longer truncated to what fits:
  `job_lines` renders every job.
- **`q` is the only quit key** (besides `Ctrl-C`). `Esc` closes one thing per press (see the
  `Esc` bullet above) and is a no-op with nothing open; it never quits.
- **Row order is per column, and `merge_keeping_order` alone is not enough.** A refresh merges
  the fresh rows onto the old order and appends whatever is new **at the end**, which is right
  for Deployed (config order), and wrong for any column whose order carries meaning: a new
  main build or a jumped queue entry drifted to the bottom over a long session. `Row::ORDER`
  fixes it per type: `Build` is `ByRankDescending` on `run_number`, `QueueEntry` is
  `ByRankAscending` on `position`, `PullRequest` is `ByRankAscending` with queued pull
  requests first (by queue position), then open ones, then drafts, and `Deployment` is
  `AsFetched`. The sort is stable and runs after the merge, so inside a group the previous
  on-screen order holds and a new pull request joins the end of its group. `Column::receive` applies it on every fetch, so the order holds from
  the first draw through every incremental refresh and never depends on what order the API
  happened to return.
- **Keys act on the focused column.** `App::with_focused` dispatches navigation to the
  column of `app.focus`; `p`/`y` use `pull_target` (the pull request of the row — the
  associated one, else the `(#N)` the run's squash title already showed on the card, built
  from the active `BuildsTab::repo`; an `Err` message when neither exists, never the run itself),
  `b`/`Y` use `build_url`. `Enter` and `o` do nothing: opening a browser on `Enter` surprised
  the user, and the open UX is to be revisited.
  `run()` reports work back through `FnMut(Request)`; `r` sends one `Request::Refresh`, `R`
  one per `Stage::ALL`, and `main` looks each stage up in `refreshers` (a stage without a
  thread is skipped). Adding a stage means one new
  type in `src/app/stages/` that implements `StageView` (a stage that owns a run overrides
  `selected_run` and `runs`, one that offers actions overrides `menu`), a `Row` impl for its
  rows, a `Stage` and a `Rows` variant, a field on `App` and an arm in each of `App::stage`,
  `App::stage_mut` and `Rows::stage`. Nothing else in `src/app/` matches on the stage, and
  `tests/stage_dispatch.rs` fails when an arm appears outside `stages/mod.rs`. A stage reads the
  rest of `App` only through the `Context` it is handed. The UI still draws by stage: arms in
  `column_title`, `draw_column`, `draw_details`, and in `column_name` and `keys_for` of the help.
- **Opens are debounced.** `p`/`b` on the same URL within `OPEN_DEBOUNCE` (1 s of
  `app.now`) of the last `p`/`b` on it is ignored, and the ignored press restarts the window:
  terminals send a key-repeat stream for a held key, which opened a tab per repeat. Ticks keep
  `app.now` moving under a held key, so a window measured from the last open would open a tab
  every second; a held key opens one, and the next press after 1 s of quiet opens again.
- **A crashed fetch is the column's error.** `refresh::spawn` catches a panic around one
  `fetch(tab)` and sends it as that tab's `Err` (`crashed: <msg>`), keeping its schedule, so
  the next interval or `r` fetches again. The panic hook `main` installs right after
  `ratatui::init()`, before any thread starts (`crash::hook`), writes `panic on <thread>: <msg>
  at <file:line>` to the call log for every panic and restores the terminal only for a panic
  on the main thread: ratatui's own hook restored it from any thread, which left a worker's
  panic with a cooked terminal and no keys (phase 54). Threads are named `<kind> worker`,
  `<Stage> fetcher` and `terminal events`. A panic in the events thread ends `run()` with
  `terminal events stopped: crashed: <msg>`, since nothing else could quit a raw terminal.
- **Refreshes coalesce in the fetcher.** `r`/`R` always send a `Request::Refresh`; each
  fetcher thread wakes through `refresh::wait`, which takes one signal and drains the rest, so
  a burst costs at most one fetch beyond the one running, and a held `r` refetches back to back
  until released, with nothing left queued after. An ask is `refresh::Ask::Watch(tab)` (the tab
  on screen, which the interval then keeps fetching) or `Ask::Once(tab)` (a write's follow-up on
  the tab it was sent from): `wait` keeps every `Once` beside the latest `Watch`, `Schedule`
  fetches it next without moving the watched tab or the interval. A `Watch` for the follow-up
  made a single-tab column fetch the hidden tab on every interval after a tab switch. Accepted:
  pending one-offs run before an overdue interval fetch and before a newly asked tab, so the
  queue on screen waits one fetch per pending one-off (about a second; 30 s each only when
  GitHub hangs to the deadline, and more than one needs writes in several repositories at once). It used to queue a fetch per key repeat, which
  kept running long after the key came up. A time window in `App` was rejected: skipping a
  column mid-fetch dropped an `r` meant to catch a change the running fetch predates.
  `refresh::spawn` takes the number of tabs to sweep (My PRs all of them with
  `background_tabs`, every other column one); `refresh::Schedule` decides what to fetch next,
  handed the current `Instant`, so its deadlines are tested without sleeping. A request fetches
  its tab only and leads the next sweep; it is checked between two tabs of a sweep, and the tab
  it fetched is dropped from that sweep. After a request the sweep's next tab goes first, and a
  request that arrives once the deadline has passed starts the sweep it leads, so a held `r` or
  quick switching never starves the hidden tabs. The price: with three or more tabs, a second
  request that arrives while the first is fetched waits for one background fetch; with two tabs
  nothing waits, since the owed tab is the only other one. The sweep keeps its own deadline, `refresh_secs` after the previous sweep ended. A deadline past
  the end of `Instant` (a `refresh_secs` near `u64::MAX`) is never due: only a request fetches.
  A sweep of one serves every request at once and restarts the interval after every fetch, the
  loop from before the sweep.
- Refresh feedback (the footer spinner and the `refreshed` wording): see `src/ui/AGENTS.md`.
- **The keymap pairs the pull request and the build.** `p`/`b` open them, `y`/`Y` copy them,
  `d` is the details pane, `Ctrl-d`/`Ctrl-u` scroll it. Each key has its own
  line of `KEYS` under a group (#222), and the help scrolls when it does not fit.
- The help pane, the changelog pane and the cards: see `src/ui/AGENTS.md`.
- The spawn lock, call logging and `gh` never inheriting the terminal: see `src/sources/AGENTS.md`.
- Deployed rows keeping their last known sha (`keep_last_known`) and `behind_main`: see `src/sources/AGENTS.md`.

## Jobs state

- **Jobs**, for the selected run of whichever of Main builds and Merge queue is focused
  (`App::selected_run`) and eagerly for the first `EAGER_JOBS` failing main builds:
  `repos/{r}/actions/runs/{id}/jobs?per_page=100`
  (`fetch::fetch_jobs`, `model::jobs::parse_jobs`, failures first). `{r}` is the run's own
  repository, read from its URL (`Build::repo`) and carried by `Request::Jobs` and
  `Request::Log`, so an infra merge-group run is asked of the infra repository; a `Stale` run
  no column lists (a hidden queue tab's included) waits until it is listed again. `run()` asks through
  `App::jobs_needed()` after every input, so a selection move, a focus change and a refresh of
  either column all trigger it; results land as `Input::Jobs` in `App::jobs`
  (`Loading`/`Ready`/`Stale`/`Refreshing`/`Failed`). The pane being open is **not** a condition:
  both columns' cards render the failing job, which is the whole point of fetching it.
  **A refresh never blanks jobs already on screen.** `App::age_jobs` runs on each
  `Data(Builds, …)` and `Data(Queue, …)`, over that column's runs only, and in Merge queue over the active tab's (aging both columns on
  either refresh fetched every running run twice per interval; aging hidden queue tabs refetched
  their running runs on every refresh): an unsettled run's `Ready` becomes `Stale` (still
  drawn, then `Refreshing` while in flight). Every `Stale` run is asked again, selected or not,
  the selected one first and one request per input: a running card nobody selected used to keep
  the job line of its last selection, so a job that failed mid-run still read `●`; dropping it instead made
  the card and pane flash sha → `jobs: loading…` → job on every refresh of a running run.
  `Loading`/`Refreshing` are never asked twice. A refetch that fails keeps the last jobs (`Ready`,
  retried on the next refresh) while the run is still going; once the run has finished it shows
  `Failed` instead, because nothing would ever ask again and the old jobs would stay forever.
  **A finished run is asked once more.** A snapshot taken while the run was running lands as
  `Ready` with running jobs; once the run is settled, `age_jobs` turns a `Ready` still holding an
  unsettled job into `Stale` and keeps every `Stale` (a re-run keeps its run id, so a `Stale`
  under a settled run is the previous attempt), and `stale_run` asks for it whether or not it is
  selected. The old line stays until the answer replaces it: dropping it instead left a passing
  unselected card on its bare sha until someone selected it.
  **A rerun from GitHub is caught by its attempt.** A rerun that starts and finishes between two
  polls never shows as unsettled, so the rule above never fires and the old attempt's jobs
  stayed forever (#32). `Build::attempt` and `Job::attempt` come from `run_attempt` (1 when
  absent); `age_jobs` also turns a settled run's `Ready` into `Stale` when its newest job
  attempt is below the run's. An empty job list carries no attempt and is never re-asked.
  `filter=latest` stamps every job with the newest attempt, the ones a `--failed` rerun did not
  run again included.
- One line per job, newest attempt wins (`parse_jobs`): see `src/model/AGENTS.md`.
