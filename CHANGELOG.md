# Changelog

## v0.66.0 (2026-12-18)
- `J` and `K` select a range of pull requests, and `S` then merges, updates, reruns, approves, marks ready, enables auto-merge on or closes all of them at once.

## v0.65.0 (2026-12-18)
- An approved pull request's details name who approved it.

## v0.64.0 (2026-12-18)
- A pull request's details name the branch it merges into and, when that branch belongs to another open pull request, that pull request.

## v0.63.1 (2026-12-17)
- Each pod's CPU and memory use sits on its own line in the details pane, so a zoomed or narrow pane no longer cuts it off.

## v0.63.0 (2026-12-17)
- A Deployed card warns on its title row when the environment's current ReplicaSet uses 85% or more of its CPU or memory limit, in orange from 85% and in red from 95%.
- The chart popup's resource line carries the CPU and memory icons under Nerd Font icons.

## v0.62.0 (2026-12-17)
- The details pane of a Deployed environment ends each pod row with its current CPU and memory use from New Relic, coloured green, yellow, orange or red as it nears the pod's limit.

## v0.61.0 (2026-12-17)
- `d` on the chart popup shows a timeline of the pods beside the chart: one bar per pod from its first to its last sample, grouped by deploy, each deploy after the first with the time it started.

## v0.60.0 (2026-12-17)
- The chart popup's legend names only the pods running now: pods replaced during the hour are drawn in grey and counted on one `N replaced` line, and colours go to running pods only.

## v0.59.0 (2026-12-17)
- The chart popup of a Deployed environment shows its pods' CPU as well as their memory: `h` and `l` switch between them, and its title names the application.

## v0.58.1 (2026-12-17)
- The memory chart reads New Relic again instead of failing on every environment.

## v0.58.0 (2026-12-17)
- `S` then `g` on a Deployed environment opens a chart of the memory each pod used over the last
  hour, read from New Relic, once `[newrelic] account_id` and the environment's `newrelic_cluster`
  are set.

## v0.57.1 (2026-12-16)
- With Nerd Font icons, each column title starts with its own icon.

## v0.57.0 (2026-12-15)
- `S` then `l` on a Deployed environment logs in to Teleport again with `tsh kube login`, then refreshes the column.

## v0.56.3 (2026-12-14)
- Zoom shows the details beside the column on a wide terminal.

## v0.56.2 (2026-12-13)
- A watched pull request whose page of My PRs keeps failing to load stays watched while it is open, and a watch that has to stop says its page keeps failing instead of that it left My PRs.

## v0.56.1 (2026-12-13)
- A page of My PRs that fails to load no longer hides the pull requests after it or moves the selection to the top; the column shows the error and keeps them.

## v0.56.0 (2026-12-13)
- Merge queue health shows the last 3 months, from the same day three months ago up to today, in place of the calendar quarter.

## v0.55.0 (2026-12-13)
- My PRs counts every pull request you have, and moving onto the last one loads the next page.

## v0.54.8 (2026-12-13)
- v0.54.8: internal changes only.

## v0.54.7 (2026-12-13)
- v0.54.7: internal changes only.

## v0.54.6 (2026-12-13)
- A watched pull request whose branch the watch updated waits for CI on the new head before merging, no longer gives up on an update that GitHub shows within a minute, and stops watching after an update made by hand.

## v0.54.5 (2026-12-12)
- A watched pull request that falls behind a base without a merge queue has its branch updated by the watch, which keeps watching the new head and merges it once its checks pass.

## v0.54.4 (2026-12-12)
- Merge queue health counts a kick even when a commit made while the pull request was queued is
  pushed after the kick, instead of reading it as removed otherwise and its later merge as one
  that skipped the queue.
- Merge queue health no longer waits for a rate limit that has already cleared after the clock
  was set back, and a limit met long ago no longer makes the next one wait up to 5 minutes.
- Merge queue health cleans up the temporary files a quit during a save left behind when you
  re-read a period with `R`, and sends no extra search when its cache folder cannot be written.
- In the merge queue health popup, the hint reads `t count` while the bars show the kick rate.

## v0.54.3 (2026-12-12)
- A watch whose enqueue of a pull request behind its base fails says it could not be added to
  the merge queue, with GitHub's own reason (first line only) when GitHub refused it.
- A watch no longer adds a pull request back to the merge queue again, spending its retries, while
  GitHub still shows the kick it already answered.
- A watch on a hidden My PRs tab that ends because the pull request is already merged holds `u`
  and `t` back on that tab until it catches up.
- A merge queue refusal with text in parentheses is no longer misread as queued or not queued.
- A watched pull request whose failed check sits beside a job waiting for an environment approval
  gets its failed run rerun, or, when that job holds the failed run itself open for 30 minutes,
  stops being watched with a reason instead of waiting forever.

## v0.54.2 (2026-12-12)
- A Deployed card older than the loaded Main builds counts only the merges it lacks on
  repositories that merge with merge commits, and its age is when the oldest of them landed.
- Counting how far an old Deployed build is behind main no longer asks GitHub for a file diff,
  waits longer after each failure instead of retrying every refresh, waits out a rate limit until
  GitHub resets it and then counts again, and counts again on `r` or once the oldest loaded build
  changes when GitHub did not know the commit.
- A Deployed card whose Teleport session has expired says `logged out? tsh kube login <name>` even
  when kubectl fails at once instead of hanging.
- A Recreate rollback reads as rolling out until its pods are available, and a scale-up from zero
  no longer reads as rolling out.

## v0.54.1 (2026-12-12)
- A pull request card names at most two running or failing checks and counts the rest as `+N`, red when a hidden check failed.

## v0.54.0 (2026-12-10)
- `Z` quiets the screen down to titles and failures: every card keeps its title line and its red lines, spinners stop, and the footer shows `☯`. `Z` again brings everything back.

## v0.53.2 (2026-12-04)
- With Nerd Font icons on, the footer shows a cube icon in the accent colour in front of the version.

## v0.53.1 (2026-12-04)
- A Deployed environment running a build older than the ones Main builds loaded shows how far behind main it is and can be synced.

## v0.53.0 (2026-12-04)
- `?` shows the keys grouped in a centred box, one per line, with what the focused column's card symbols mean, and scrolls with `j`/`k` on a short terminal.

## v0.52.1 (2026-12-03)
- A watched pull request is merged by conveyor itself, without turning on GitHub's auto-merge, and its watch ends as merged however the pull request got merged.
- A watched pull request that falls behind a base without a merge queue ends its watch with a mark asking to update the branch, instead of waiting forever.

## v0.52.0 (2026-12-03)
- The merge queue health chart has a title naming what a bar counts and how long it covers.
- `t` in the merge queue health popup switches the bars between kicked pull requests and the kick rate.
- A selected merge queue health bar shows its value on the scope line, and the kicked row of the totals is drawn in the bars' red.

## v0.51.0 (2026-12-03)
- Merge queue health keeps the months that have ended on disk, so a long period opens in seconds after its first reading; `R` in the popup reads a period whole from GitHub again.

## v0.50.8 (2026-12-03)
- Merge queue health totals add up to the pull requests queued, with a `still queued` row while some wait, and a new insight counts the merges that skipped the queue.

## v0.50.7 (2026-12-03)
- A Deployed card whose cluster stopped answering through Teleport says how to log back in: `logged out? tsh kube login <cluster>`.

## v0.50.6 (2026-12-03)
- A watched pull request GitHub refuses to queue because it is already merged now ends its watch as merged instead of showing as already queued.

## v0.50.5 (2026-12-03)
- A watched pull request that has fallen behind its base is added to the merge queue once it is green, instead of waiting forever.

## v0.50.4 (2026-12-03)
- Switching periods in merge queue health while GitHub's rate limit is spent waits out the limit instead of sending a burst of calls.

## v0.50.3 (2026-12-03)
- After opening k9s on a terminal that does not answer a cursor query in time, the shell prompt comes back where it was when conveyor quits; that terminal shows the shell instead of the loading screen while k9s starts.

## v0.50.2 (2026-12-03)
- A Deployed card no longer says its environment is rolling out when a pod turns unready, the Deployment scales up or its pods cannot be read, so how far it trails main stays on the card.

## v0.50.1 (2026-12-03)
- When k9s fails to start, the reason it gave stays on screen until you press a key.

## v0.50.0 (2026-12-03)
- A Deployed card says `rolling out 2/4` while its environment's pods are being replaced, and goes
  back to its marker once the rollout is done.

## v0.49.0 (2026-12-03)
- `c` in the Deployed `S` popup copies the merges an environment is missing as Markdown, ready to paste in Slack.

## v0.48.1 (2026-12-03)
- Merge queue health lists its totals as a tree under the chart, and an Insights line counts the kicked pull requests that later merged unchanged.

## v0.48.0 (2026-12-03)
- Deployed cards say how long an environment has been behind main (`↓17 · 3h`), and how far it
  trails the environment listed before it (`↓4 uat · ↓21 · 5h`).

## v0.47.1 (2026-12-03)
- Opening k9s from the Deployed column shows a loading screen with the environment, its context and namespace until k9s draws, instead of the shell's old output.

## v0.47.0 (2026-12-03)
- `u` in the Deployed column's `S` popup syncs an environment that is behind main through its
  ArgoCD application, after one `y`. An environment opts in with `argocd_app` under its
  `[[repo.deploy.env]]`; the footer says what to do when ArgoCD cannot be reached, you are not
  logged in or the sync is refused.

## v0.46.1 (2026-12-03)
- Merge queue health (`H`) reads four pages at once, so this year and last year load in under
  half the time. When GitHub's rate limit answers, the popup says it is waiting and reads
  one page at a time; a page lost to a network drop is read again instead of failing the year.

## v0.46.0 (2026-12-03)
- A watched pull request merges itself once its checks pass: watching turns auto-merge on where GitHub allows it, else conveyor merges it, or adds it to the merge queue, when it is green.
- A watched pull request in the merge queue stays watched, and is added back when failing checks kick it out, each time spending one retry.

## v0.45.0 (2026-12-02)
- Watch a pull request with `w` in the My PRs `S` popup: conveyor reruns its failed checks on each refresh, up to `prs.watch_retries` times (default 5), and stops by itself on a push, conflicts, requested changes, a merge or close, or a failed rerun. A watched card shows a cyan eye.

## v0.44.0 (2026-12-02)
- The merge queue health popup (`H`) also shows this quarter, this year and last year: `←/→`
  reach them after this month, with bars of up to four weeks so a year fits the chart. A year
  on a busy queue can take minutes to read; the progress line counts the calls.

## v0.43.0 (2026-12-02)
- `H` on the Merge queue column shows how healthy the repository's merge queue is: a chart of
  the pull requests that failing checks kicked out of the queue today, this week or this month,
  with how many were queued, merged, kicked or removed otherwise.
- `H` is now taken, so a `[ui.keys]` tab key set to `H` is refused at start; pick another key.

## v0.42.0 (2026-12-02)
- `S` on an environment in the Deployed column offers `k  open in k9s`: k9s opens on that
  environment's pods, and quitting it brings conveyor back where it was.

## v0.41.2 (2026-12-02)
- v0.41.2: internal changes only.

## v0.41.1 (2026-12-02)
- v0.41.1: internal changes only.

## v0.41.0 (2026-11-18)
- The focused column's border is drawn in the colour of the selected card's bar, so the column the keys act on stands out at a glance.

## v0.40.0 (2026-11-18)
- `S` on a Merge queue row offers `e` to remove the pull request from the merge queue and `i` to move it to the front; both ask first.
- A Merge queue card shows a removal or a move in flight, and the reason when GitHub refuses one.

## v0.39.0 (2026-11-18)
- The Deployed column has one tab per `[[repo.deploy]]`, named by its `system`: add several deploys, on one `[[repo]]` or on several, and switch between them with `Tab`, `S-Tab` or `1`-`9` while Deployed is focused. Switching leaves Merge queue and Main builds where they are.
- Every Deployed tab is read in the background on its own `refresh_secs`, so a tab is already filled when you switch to it.
- The `↓N` behind count and the `b` and `Y` links of a Deployed row follow the repository of the tab shown.
- `conveyor` refuses a config where two deploys share a `system` (case ignored), or where one of several deploys has no `system`, naming the system or the repository.

## v0.38.0 (2026-11-18)
- Approve someone else's pull request from the `S` popup with `v`, after a `y` to confirm. On
  your own pull request, or one you already approved, it is shown dim with the reason.

## v0.37.0 (2026-11-18)
- A `[[repo]]` can set its own `merge_method`: merging a pull request, or enabling auto-merge on it, uses the method of its repository, and `[prs] merge_method` for every other one.

## v0.36.0 (2026-11-18)
- Main builds shows the same repository tabs as Merge queue, and the tab keys switch both columns from either one.
- A repository without a merge queue shows a dim `no merge queue` instead of an error, its name is struck through in the Merge queue's tabs, and its builds are one tab away.

## v0.35.4 (2026-11-17)
- A config with a `refresh_secs` below 5 no longer loads: conveyor starts on the defaults and
  names the file and the setting. A refresh of every second or so ran out the GitHub rate
  limit; write 5 or more.
- A very large `refresh_secs` no longer stops its column refreshing after the first load.
- A `limit` or a number of `builds` outside 1 to 100 is refused at start, instead of failing in
  its column or showing a page size nobody asked for.
- A `details_percent` of 0 or 100 and above, or a `min_column_width` above 16383 is refused at start,
  instead of hiding the columns or wrapping the width around.
- A `[[repo]]` name that is not `owner/name`, or an environment with a blank name or
  deployment, is refused at start instead of failing later in its column. A missing `context`
  or `namespace` still means kubectl's current ones.
- Two `[[repo]]` of one name (in any case) on the same branch and workflow are refused at start
  instead of showing the same tab twice; one repository on two branches still loads. Two
  environments of one name in a deploy are refused instead of sharing one card's selection
  and marks.
- A `[[repo.deploy]]` with no environment, a second `[[repo.deploy]]` on a repository, or a `[[repo.deploy]]` on more than one
  repository, is refused at start, naming the one conveyor reads, instead of being ignored
  without a word.

## v0.35.3 (2026-11-17)
- With several `[[repo]]`, Main builds shows the builds of the repository the Merge queue
  shows, and switches with it. Every repository's builds refresh in the background on its own
  `refresh_secs`, and Deployed keeps reading its own repository's builds.

## v0.35.2 (2026-11-17)
- A pull request title with emoji or Chinese, Japanese or Korean characters now ends inside
  the confirm dialog instead of being cut at its border, and keeps a card's age in place.
- A failing check with such a name no longer pushes the next one past the card's edge, and a
  tab bar of such tab names ends with `…` at the column's edge.
- A Deployed card whose branch name holds such characters keeps its last one inside the card,
  and a tab key set to such a character keeps the help's descriptions in line.
- A single failing check whose name is longer than the card now shows, cut with `…`, instead of
  leaving the card's checks line empty.

## v0.35.1 (2026-11-17)
- A column no longer sits on `fetching…` until conveyor restarts when GitHub stops answering: a `gh` call that has not answered within 30 s is stopped, the column shows `gh did not answer within 30s` with its last rows kept, and the next refresh (or `r`) tries again. The failed step's log waits 60 s, since it downloads the whole run's log.
- An action that has not answered within 60 s (merge, update, a status change, rerun) is stopped too, so later actions of the same kind are no longer stuck behind it. Its card says what may already have happened instead of calling it failed, for example `! may be merged`, the footer adds `no answer in 60s`, the details pane (`d`) tells when conveyor stopped waiting, and conveyor reloads the column as it would after a success. After a merge, an add to the merge queue or enabling auto-merge that timed out, updating the branch and converting to draft wait until My PRs has caught up, as after one that answered.

## v0.35.0 (2026-11-17)
- Main builds reads the repository's own default branch instead of a branch named `main`, so a repository built on `master`, `develop` or `trunk` fills the column and its Deployed rows tell how far behind they are.
- A new optional `branch` key under `[[repo]]` picks another branch for Main builds. When the default branch cannot be read, the column shows the error instead of staying empty.

## v0.34.5 (2026-11-17)
- Two pull requests with the same number in different repositories stay apart in My PRs: a
  refresh keeps the selection on the one you picked, a write or a failure on one no longer
  blocks or marks the other, and a merge of one no longer holds the other back.
- While My PRs lists more than one repository, the `S` popup and the confirm dialog name the
  repository (`Manage infra#12`, `merge infra#12 <title>?`), with its owner when two share a
  name (`Manage me/webapp#12`).

## v0.34.4 (2026-11-17)
- v0.34.4: internal changes only.

## v0.34.3 (2026-11-17)
- v0.34.3: internal changes only.

## v0.34.2 (2026-11-17)
- A crash in a background fetch or action no longer leaves the terminal broken (keys echoed, `q` not quitting) or a column, pane or card waiting forever. The crash shows where the result would have, as `crashed: <reason>`: as the column's error, in the jobs or log pane, or as the failure mark on the card. The next refresh or action works again, and the crash is written to the call log (`conveyor log`).

## v0.34.1 (2026-11-17)
- v0.34.1: internal changes only.

## v0.34.0 (2026-11-17)
- conveyor no longer needs a Nerd Font: the pull request icon on a My PRs card is now a plain arrow (`↑` open, `→` in the merge queue, `≈` draft), in the same colours, so no card shows a box.
- To get GitHub's pull request icons back, add `icons = "nerd"` under `[ui]` in your config (needs a Nerd Font as the terminal font).

## v0.33.0 (2026-11-17)
- `conveyor --demo` shows all four columns filled with made-up `acme/*` pull requests, builds and deployments, so you can try conveyor without `gh`, `kubectl` or a config file. Nothing it shows is real and no action changes anything.

## v0.32.0 (2026-11-17)
- Install with Nix on Linux or an Apple silicon Mac: `nix --extra-experimental-features 'nix-command flakes' profile install github:piacsek/conveyor/stable` (or try it with `nix --extra-experimental-features 'nix-command flakes' run github:piacsek/conveyor/stable`). The `stable` branch always points at the newest release.

## v0.31.4 (2026-11-17)
- The help view says that `Esc` dismisses the error a failed action leaves on a card.

## v0.31.3 (2026-11-17)
- v0.31.3: internal changes only.

## v0.31.2 (2026-11-16)
- v0.31.2: internal changes only.

## v0.31.1 (2026-11-16)
- v0.31.1: internal changes only.

## v0.31.0 (2026-11-16)
- Every My PRs tab loads at start and refreshes on the interval, so a tab is already filled
  when you switch to it; set `background_tabs = false` under `[prs]` to fetch only the tab shown.

## v0.30.1 (2026-11-15)
- The screen redraws at the new size as soon as the terminal is resized.
- Ages, the refresh spinner and the follow-up reload of My PRs keep moving while a key is held.

## v0.30.0 (2026-11-15)
- Merge queue shows one tab per configured repository, switched with Tab, Shift-Tab or 1-9.

## v0.29.0 (2026-11-15)
- The column titles can be renamed in a new `[ui.titles]` table (`prs`, `queue`, `builds`, `deployed`), each optional. The new name shows on the column, in the tabs of a narrow terminal and in the `?` help, followed by the repository or system when one is configured.

## v0.28.0 (2026-11-15)
- My PRs can hold several tabs, each a named search set with `[[prs.tab]]`, shown as a bar at the top of the column.
- `Tab` and `Shift-Tab` switch the My PRs tabs and `1` to `9` pick one; `h` and `l` move between columns. The tab keys can be changed in `[ui.keys]`.

## v0.27.0 (2026-11-13)
- A pull request number on a card is a link: in a terminal that supports hyperlinks, hover it and click (Cmd-click in iTerm2) to open the pull request in the browser. Works in all four columns.

## v0.26.1 (2026-11-13)
- v0.26.1: internal changes only.

## v0.26.0 (2026-11-12)
- A failed action (merge, update, status change, checkout or rerun) leaves a red `! <action> failed: <reason>` line under the title of the card it was started from, so a later result can no longer wipe it from the footer before you read it. An update that hit conflicts and a rerun where any run failed count as failures.
- `d` on a marked card starts with the whole reason and the time it landed.
- The column title counts the marked cards (`My PRs (5) !1`), in the tabs of a narrow terminal too.
- A mark goes away when you start a new action on that card, press `Esc` with the card selected (after the details pane and zoom, before the filter), or when the card leaves its column.

## v0.25.0 (2026-11-12)
- `S` works on another pull request while an action on the first one is still running; only the pull request with an action on its way refuses it.
- A pull request card with an action on its way shows a spinner in place of its check mark and names the action (`marking ready…`, `merging…`) on its second line until the result lands.

## v0.24.2 (2026-11-12)
- Main builds appears much sooner on the first load: the pull requests of all its runs are asked for in one request instead of one request per run (about 4 s instead of 27 s for 30 builds).
- The Deployed column asks for the pull requests of all its environments in one request as well.

## v0.24.1 (2026-11-11)
- In the `S` popup of My PRs the close action reads `x  close PR` instead of `x  close`.

## v0.24.0 (2026-11-10)
- `S` then `c` checks the selected pull request out locally with `gh pr checkout`. The footer says where it landed, or git's reason when it could not (uncommitted changes, a branch already open in another worktree).
- The checkout runs in the `path` set under the repository's `[[repo]]`, a new optional key, and otherwise in the directory conveyor was started in.
- A checkout is refused when that directory is not a clone of the pull request's repository, instead of fetching the pull request into it.

## v0.23.2 (2026-11-09)
- The Deployed column asks all its environments at the same time, so one that does not answer no longer makes the others wait their turn behind it.
- A `gh` or `kubectl` call that hangs can no longer hold up another call that happened to start at the same moment (macOS).

## v0.23.1 (2026-11-09)
- The Deployed column no longer sits on `fetching…` for 40 seconds when a cluster stops answering: kubectl is cut off after 15 seconds and the row says `kubectl did not answer within 15s`.
- A Deployed row that failed shows kubectl's reason (for example `error: You must be logged in to the server`) instead of an internal log line.

## v0.23.0 (2026-11-09)
- A Deployed card shows a yellow `⚠` when a pod is stuck (CrashLoopBackOff, an image that cannot be pulled, no node to run on) or the rollout stalled while the app still serves, with the reason on the card.
- A Deployed card shows a red `‼` when nothing is serving (no pod of the deployment is available), and a yellow `⚠` when it runs short of pods but still serves.
- A Deployed card shows a grey `?` when its pods could not be read, so a missing permission never looks like a healthy app.
- `d` on a Deployed card lists the kube context, namespace and deployment, the replica counts, the failing conditions and every pod with its status, restarts, age, version and last exit reason.

## v0.22.0 (2026-11-06)
- Conveyor writes a log: one line per `gh` and `kubectl` call with its arguments, how long it took and how it ended, plus when the TUI started and quit.
- `conveyor log` prints where the log is (`~/.local/state/conveyor/conveyor.log`); `conveyor-dev` keeps its own `conveyor-dev.log`.
- Each start keeps the previous session's log as `.log.1`.

## v0.21.2 (2026-11-06)
- On a pull request whose base has a merge queue, `S` then `m` reads `add to merge queue` and adds it the way GitHub's "Merge when ready" does, so it works on repositories with auto-merge turned off.

## v0.21.1 (2026-11-03)
- The `S` menu no longer ends with a hint line; it lists the actions and nothing else.

## v0.21.0 (2026-11-03)
- `S` opens one popup with everything you can do to the selected pull request or main build; actions that do not apply are listed with the reason.
- `X`, `M` and `U` are gone: rerun failed jobs is `S f`, merge is `S m`, update the branch is `S u`.
- From `S` you can also mark a pull request ready or convert it to draft (`t`), turn auto-merge on or off (`a`), take it out of the merge queue (`e`) and close it (`x`).
- Only merge, enabling auto-merge, close and a rebase ask for `y`; the other actions run as soon as you press their letter.
- A pull request card says `auto-merge` while auto-merge is on.

## v0.20.1 (2026-11-02)
- A merge, rerun or branch update that finishes while the changelog or help is open shows its result in that pane's footer.

## v0.20.0 (2026-11-02)
- `c` shows this changelog; `j`/`k` and `Ctrl-d`/`Ctrl-u` scroll it, any other key returns.

## v0.19.2 (2026-11-02)
- My PRs reloads once more 10 s after a rerun (`X`) from My PRs or a branch update (`U`) that changed the branch, so the card catches up with GitHub.

## v0.19.1 (2026-11-02)
- A run rerun from GitHub drops the previous attempt's jobs instead of mixing both.

## v0.19.0 (2026-11-02)
- `U` updates the selected pull request's branch after a y/n dialog; `prs.update_method` picks merge (default) or rebase.
- Confirm prompts open as a centred dialog over the whole body.
- `U` waits while a merge is in flight or about to refresh; `M` waits while an update is in flight.

## v0.18.0 (2026-11-02)
- `M` merges the selected pull request after a y/n prompt, pinned to the head commit on the card.

## v0.17.0 (2026-11-02)
- `X` reruns failed jobs after a y/n prompt: the newest main build, or the finished runs behind a pull request's failing checks.

## v0.16.2 (2026-11-02)
- Holding `r` or `R` no longer queues a fetch per key repeat; refreshes coalesce.

## v0.16.1 (2026-11-02)
- My PRs lists queued pull requests first, then open ones, then drafts.
- A queued pull request shows the merge queue icon.

## v0.16.0 (2026-11-01)
- Each check says how long it took, or how long it has been running.
- Jobs and runs in the details pane tick while running and keep their seconds.

## v0.15.1 (2026-11-01)
- A cancelled run's leftover job no longer fails the card once a newer run exists.

## v0.15.0 (2026-11-01)
- PR cards show the pull-request icon: green when open, grey when draft.

## v0.14.1 (2026-11-01)
- A PR's checks show once each, from the newest workflow run, across every page of checks.
- The card's check state follows those checks, not GitHub's rollup.
- A refresh keeps the jobs on screen, and a run that finishes unselected ends on its final jobs.

## v0.14.0 (2026-11-01)
- My PRs shows pull requests you authored or are assigned to; queries may use `OR`.

## v0.13.1 (2026-09-14)
- `L` opens the log in its own pane beside the details, resting at its last line.

## v0.13.0 (2026-09-14)
- `L` shows the failed step's log.
- `/` filters every column; `Enter` keeps the filter, `Esc` clears it, titles show visible/total.
- `Esc` closes details, then zoom, then the filter; `1`-`4` focus a column.
- The help names the focused column and says what `p` and `b` do there.
- Deployed `b` and `Y` fall back to the commit page when no fetched main build matches.

## v0.12.1 (2026-09-14)
- Only http(s) URLs are opened in the browser.

## v0.12.0 (2026-09-11)
- A build card's title gets a line of its own.
- A cancelled run no longer blames the jobs it killed.

## v0.11.0 (2026-09-11)
- A queue entry's merge-group run speaks for the entry; cancelled runs get the `⊘` glyph.
- The newest merge-group run wins.

## v0.10.0 (2026-09-11)
- Queue cards show their merge-group run and its jobs.

## v0.9.0 (2026-09-11)
- `Ctrl-d` and `Ctrl-u` scroll the details pane.

## v0.8.0 (2026-09-11)
- `p` opens the pull request and `b` the build; `Enter` does nothing.
- `d` opens the details pane (it was `p`); `Y` copies the build URL next to `y` for the pull request.
- Only the focused column highlights its selected card.
- The details pane carries no URLs.

## v0.7.0 (2026-09-10)
- `q` is the only quit key; `Esc` leaves zoom.

## v0.6.1 (2026-09-10)
- A missing pull request for a commit is retried after a while instead of being remembered forever.

## v0.6.0 (2026-09-10)
- `z` zooms the focused column to the full width.
- Deployed cards put one field per line, with the pull request title wrapped.
- Main builds stay newest first and the queue in position order on every refresh.

## v0.5.1 (2026-09-10)
- A Deployed row behind main shows a half circle, not the running dot.

## v0.5.0 (2026-09-10)
- Cards with a cyan selection bar replace numbered rows.
- Main builds show the failed job and step.
- `R` refreshes every column; `b` opens the build behind the selected card.

## v0.4.0 (2026-09-10)
- Deployed column: what each environment runs, read through kubectl.

## v0.3.0 (2026-09-10)
- Main builds column, with the pull request behind each run.
- The footer shows when the data was refreshed.

## v0.2.0 (2026-09-10)
- Merge queue column, with each entry's merge-group run.
- `[[repo]]` tables in the config.

## v0.1.0 (2026-09-10)
- My PRs column: checks, review and merge state, filter, details, open and copy.

## v0.0.1 (2026-09-10)
- `conveyor config` prints the effective config; `--help` and `--version`.
