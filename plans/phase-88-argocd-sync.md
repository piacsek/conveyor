# Phase 88: sync an environment that is behind main from the Deployed column (#174)

## Context

Issue #174, the owner's: an environment whose ArgoCD application has auto-sync off falls
behind `main` (the Deployed card reads `↓N`), and catching it up means the ArgoCD web UI. `u` in
the Deployed `S` popup runs `argocd app sync <app> --async` for the environment, after one `y`.
An environment opts in with `argocd_app` under its `[[repo.deploy.env]]`. Phase 85 is skipped on
purpose: the owner runs that sweep by hand later.

## Verified facts (2026-12-03, at `fda0840`)

- The Deployed popup offers `k` only (`DeployedStage::menu`); its subject is the row key, a hash
  of the environment name (`Row for Deployment`). `S` already refuses while the column's last
  refresh failed, with no row selected, and while a write runs on the row (`busy_with`, by the
  focus's `pull_group`, `[Deployed]` for Deployed).
- `Pending::pull` and `App::reconfirm` name a pull request (repository and number); a sync has
  none, so both move to the row key (`pull_key` for the pull request writes, unchanged).
- `u` is a My PRs popup letter; it is no Normal-mode key (`config::IN_USE`), so it can write.
- `runner::run` gives a call with a deadline its own process group, drains both pipes and kills
  the group at the deadline; `CliKubectl` is the precedent for a program other than `gh`.
- The demo's `api` staging runs `b7e4d2c9`, the second main build: `↓1`; prod runs the fourth.
- No real `argocd` was run. The stderr patterns are the issue's.

## Decided

Given by the orchestrator:

1. `u  sync` in the Deployed `S` popup. Dim with `no argocd_app for <env>` when the environment
   has none, and with `<env> is up to date with main` at `↓0`.
2. The confirm reads `sync <app> (<env>, ↓N behind main)?`; only `y` goes on, re-derived
   through `App::reconfirm`.
3. `argocd app sync <app> --async` through `runner::run`, a null stdin, with a deadline; an
   `argocd` shim in the tests.
4. The footer per the issue's table; success reads `sync of <app> started` and refreshes the tab
   the sync was started in.
5. A failure marks the card (`! sync failed: …`); `Esc` clears it; the busy-row refusal of `S`
   applies.
6. `argocd_app` per `[[repo.deploy.env]]`, optional; blank is an error naming the file;
   `conveyor config` prints it when set (as `path`).
7. README `## Dependencies` names `argocd` as optional.
8. The demo's `api` staging gets `argocd_app = "acme-staging"`.

Decided by the builder:

9. The deadline is 30 s, `gh`'s read deadline: `--async` returns once the server accepted the
   sync, about a second when reachable, so 30 s leaves a slow VPN handshake or token refresh room
   while the row is never busy for a minute as a `gh` write's 60 s would. kubectl's 15 s was cut
   for a refresh that runs every interval; a sync runs once, by hand.
10. The runner's own timeout keeps the issue's wording and adds the uncertainty (review round 1):
    `can't reach ArgoCD: connect to the VPN and retry; the sync may have started`, an unanswered
    write (`! may be syncing`, no "failed"), and the tab refreshes as on a success, since
    `--async` may have reached the server. A stderr pattern stays a plain failure: the server
    said it could not be reached.
11. An environment whose sha is not among the loaded main builds (`○`, or no sha) is dim too:
    `can't tell how far <env> is behind main`. The confirm needs `↓N`, and an unknown distance
    is not a reason to deploy.
12. `<server>` in `run argocd login <server>` stays literal: conveyor does not know the server,
    which lives in argocd's own config.
13. Not logged in is recognised by `code = Unauthenticated`, `token is expired`, `argocd login` and
    `server address unspecified`; permission by `code = PermissionDenied` only (the OS's
    `permission denied` on a local file is not ArgoCD's RBAC); unreachable by the network forms
    only, never a bare `timeout` an app name could hold. Any case. Unreachable is tried first,
    then not logged in, then permission. Anything else reads argocd's first fatal line, else
    its last line that is no warning (the grpc-web hint is a `WARN` line before the reason).
20. A row whose last read failed is dim (`can't read <env>; press r`): its `↓N` is the last
    known one (review round 1).
21. `y` after main moved reads `main moved; press S again` rather than the generic changed line
    (review round 1).
22. After the clean round 2: a refused sync reads `check the app name or ask for sync access`,
    since ArgoCD answers a missing app with `PermissionDenied` too; an `argocd_app` with spaces
    around it or starting with `-` is refused at load, as `branch` is.
14. The app name travels on the target and is compared at `y`, so an `argocd_app` changed by a
    config reload would refuse; there is no reload today, so this only guards the row.
15. The help's `S` line lists the actions, so it gains `sync` (`ui::help::KEYS`, the README
    table and the help snapshot).
16. A Deployed row's key is its environment and its target (context, namespace, deployment), not
    the name alone: the demo has `staging` in both deploys, and a sync on one must not hold the
    other busy or mark it.
17. Deployed cards draw the busy spinner, the `syncing…` word and the failure mark, as PR,
    queue and build cards do; they drew neither before, since nothing wrote from Deployed.
18. `tui` in `main` takes the config and its error as one pair, so the `argocd` it gains keeps it
    under clippy's argument limit without an `allow`.
19. Screenshots: a new `sync` shoot (the confirm on the demo's staging) and `docs/k9s.png`
    rerendered, since its popup now lists `u`. `docs/details.png` does not change.

## Design

- `config::DeployEnv::argocd_app: Option<String>`, checked in `config/values.rs`.
- `Deployment::argocd_app`, copied by `DeploySource::row` like `context`.
- `src/sources/argocd.rs`: the `Argocd` trait (`sync(app)`), `CliArgocd` and its error table;
  `Demo` implements it and refuses like every demo write.
- `src/app/actions/sync.rs`: `SyncTarget { env, app, behind }`, `Pending::Sync`,
  `WriteKind::Sync`, `confirm_sync`, `receive_sync`; `Input::Synced`, `Request::Sync`,
  a `sync` worker in `main`.

### States

| External state | What conveyor does | Card and footer |
| --- | --- | --- |
| No `argocd_app` on the environment | nothing | `u  sync · no argocd_app for <env>`, dim |
| `↓0` | nothing | `u  sync · <env> is up to date with main`, dim |
| No sha, or a sha not among the loaded main builds | nothing | `u  sync · can't tell how far <env> is behind main`, dim |
| `↓N`, N > 0 | asks | `sync <app> (<env>, ↓N behind main)?` |
| `y`, the row unchanged | runs the sync | spinner, `syncing…`; footer `syncing <app>…` |
| The row's last read failed | nothing | `u  sync · can't read <env>; press r`, dim |
| `y` after a refresh moved the row to `↓0` | nothing | footer `<env> is up to date with main` |
| `y` after main moved the row to another N | nothing | footer `main moved; press S again` |
| Any other key at the confirm | nothing | footer `sync cancelled` |
| `S` while the sync runs | refused | footer `syncing <app>…` |
| The sync answered 0 | refreshes the tab it was sent from | footer `sync of <app> started`; `↓N` drops as the rollout lands |
| `argocd` not on PATH | marks | footer `argocd not found on PATH; install the argocd CLI` |
| stderr holds `dial tcp`, `no such host`, `i/o timeout`, `context deadline exceeded`, `code = unavailable`, `connection refused` | marks | footer `can't reach ArgoCD: connect to the VPN and retry` |
| No answer within 30 s | marks as uncertain, refreshes the tab | `! may be syncing`; footer `can't reach ArgoCD: connect to the VPN and retry; the sync may have started` |
| Not logged in or token expired | marks | footer `not logged in to ArgoCD: run argocd login <server>` |
| `code = PermissionDenied` (also a missing app) | marks | footer `ArgoCD refused the sync of <app>: check the app name or ask for sync access` |
| Anything else | marks | footer argocd's first `FATA`/`level=fatal` line, else its last non-warning line, else `argocd exited with <code>` or `argocd stopped by a signal` |
| A marked card, `Esc` | clears the mark | |
| Demo | marks | footer `demo: nothing was changed` |

### What it reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `argocd` on PATH, its login and server (its own config) | the footer rows above | argocd reads them at each call | the user's own argocd, nothing stored by conveyor |
| `argocd_app` in the config | `u` dim; blank, spaced or `-`-led refused at load | read at load only | |

### Text it draws

| Case | What shows |
| --- | --- |
| Narrowest terminal (the dialog's 56-cell cap and its 3 wrapped lines) | a long app name wraps, cut with `…` past 3 lines; `?` stays on the last |
| A CJK environment name | wrapped by display width as every dialog line |

## Tasks

1. The plan and this phase's rows.
2. `argocd_app` in the config.
3. `CliArgocd` and its errors.
4. The `u` offer, the confirm and the write; the worker; the demo.
5. README, guides, the fragment.

## Outcome

- `u  sync` in the Deployed `S` popup runs `argocd app sync <app> --async` after one `y`, for an
  environment with `argocd_app` that is `↓N` behind main; the footer reads `sync of <app> started`
  and the tab refreshes, or reads what to do next per the issue's table and marks the card.
- `argocd_app` is a new optional key of `[[repo.deploy.env]]`; blank is refused naming the file.
- Deployed cards spin, read `syncing…` and carry failure marks; a Deployed row's key now holds its
  target, so the same environment name in two deploys is two rows.
- `Pending` and `App::reconfirm` work on a row key, not a pull request.
- Review round 1: the deadline became an uncertain write that refreshes; the fallback reads
  argocd's fatal line past the grpc-web warning; the patterns lost the bare `timeout` and the OS's
  `permission denied`; a row that failed to read is dim; `main moved` has its own line.
- Review round 2 was clean (no must or should). Its cheap minors were fixed after it without a
  new round: `code = unauthenticated`, the refused wording that also covers a missing app, and
  `argocd_app` refused with spaces around it or a leading `-`. Left, listed in the pull request:
  a server-side gRPC network error also reads "connect to the VPN"; after a started sync the card
  keeps `↓N` and `u` is offered again, and ArgoCD refuses the second sync; `S` refuses a row while
  its sync runs, so `k` waits up to 30 s.
- Tests: `tests/argocd.rs` (the shim: argv, log, every unreachable pattern, the deadline, login,
  permission, other), `tests/manage/sync.rs` (the popup, confirm, write, mark, tabs),
  `tests/e2e/argocd.rs` (the real binary under tmux, the shim's argv), and lines in
  `tests/config_values.rs`, `tests/demo.rs`, `tests/prs/help.rs`.

## Hurdles

- `process` The popup tests were written, then the production code, before running them red; each piece was broken afterwards to show its red run → none
- `test-seam` A first break of the row key changed only one side of the comparison and proved nothing about the cross-tab test; breaking `deployment_key` itself did → none
- `design` Deployed cards had no busy word or failure mark, since nothing wrote from that column; the sync needed both → code
- `review-loop` Round 1 found the deadline worded as a plain failure, against the rule that a timed-out write is uncertain; the issue's table had put `timeout` under unreachable → code
- `api-shape` No real `argocd` could be run, so the stderr patterns came from the issue and two rounds narrowed them (a bare `timeout`, the OS's `permission denied`, a bare `unauthenticated`) → none
