# Phase 103: `l` in a Deployed environment's popup logs in to Teleport again

## Context

The owner's request, approved with `gaswtr`. A Deployed row whose Teleport session expired
already says `logged out? tsh kube login <cluster>` (#203), but the user then has to leave
conveyor, run it in a shell and come back. The `S` popup of a Deployed row (`Manage <env>`:
`k` open in k9s, `u` sync, `c` copy missing) gains `l`, which hands the terminal to
`tsh kube login <cluster>` the way `k` hands it to k9s, then refreshes the column.

## Verified facts (2026-12-15, at `da4a8f3`)

- `DeploySource::fetch` reads the kubeconfig (`Kube::kubeconfig`, `kubectl config view -o json`)
  only when some row's Deployment call timed out or failed naming `Active profile expired` or
  `executable tsh failed` (`logged_out` in `src/sources/fetch.rs`), and sets
  `Deployment::teleport_cluster` only on such rows.
- `ui::rows::login_again` draws the hint whenever `teleport_cluster` is set; the card and the
  details pane both call it.
- `keep_last_known` carries the sha, image, pull request and age of a failed row, not its
  `teleport_cluster`; every fetch sets it afresh.
- `Opener::k9s` is the one handover: `SystemOpener::k9s` suspends the events thread, ignores
  SIGINT and SIGQUIT, peeks at the shell's cursor, draws the splash, leaves raw mode, saves and
  restores the tty mode, runs k9s, holds a nonzero exit until a key, takes the screen back.
  `DemoOpener::k9s` refuses with `demo: k9s is not run`; `run()` sets `resuming` when the
  terminal was left, so keys typed meanwhile are dropped until `Input::Resumed`.
- `tsh kube login <cluster>` prints to the terminal and may prompt (password, OTP) or open a
  browser for SSO; it does not draw a full screen of its own like k9s. It switches kubectl's
  current-context to that cluster (accepted by the owner).
- `S`'s actions are not in `ui::help::KEYS`, and the README names k9s only under Dependencies.
  `docs/details.png` shows no popup.

## Decided

1. Every Deployed fetch reads the kubeconfig once, whatever its rows answered, and every row on
   a context whose user runs `tsh kube credentials --kube-cluster …` carries its cluster. The
   hint still shows only on a logged-out row: `logged_out` moves to `Deployment::logged_out`,
   which `login_again` asks too. A kubeconfig that cannot be read or parsed gives no cluster to
   any row and never fails the column. Cost: one `kubectl config view` per Deployed fetch, a local
   read that reaches no cluster.
2. `l  log in to Teleport` is offered on every Deployed row. On a row with no cluster it is dim
   with `not a Teleport context` (the smallest wording, like `no argocd_app for <env>`). It acts
   on the letter, no `y`: it writes nothing to GitHub or a cluster, and `tsh` itself asks for what
   it needs. `l` is a Normal-mode key (focus right), the third exception after `c` and `k`, since
   it writes nothing.
3. The handover is generalised, not copied: `Handoff` (`K9s(K9sTarget)` or
   `TshLogin(TshTarget)`) travels on `Choice::HandOver` and `Action::HandOver`, and
   `Opener::hand_over` replaces `Opener::k9s`. Each handoff names its program, builds its
   command and words its exit (`k9s exited with 3 (see its log: k9s info)`, `tsh exited with 1`);
   `tsh` missing reads `tsh not found on PATH`, the demo `demo: tsh is not run`. tsh does not
   take the alternate screen, so its handover leaves conveyor's alternate screen with no splash
   and no shell-cursor peek: its prompts and output show on the shell screen, and a nonzero exit
   is held under them as k9s's is.
4. After a handover that left the terminal, `l` asks for a refresh of the shown Deployed tab
   (`App::refresh_request`), so the rows read with the new session at once.
5. No screenshot: the popup is not in `docs/details.png` and the main interface does not change.
   The known limit on the hint naming only the kube cluster covers the hint only (item 6).
6. Review round 1: `l` runs the `tsh` the kubeconfig's exec names, with its `--proxy` and
   `--teleport-cluster` passed as `--proxy` and `--cluster` (flag names read from
   `tsh kube login --help`, Teleport v16), so it logs in where kubectl's exec does; the card's
   hint stays short. tsh gets the cursor shown. kubectl's current-context is read before and
   after and put back when tsh changed it, a failure named in the footer. The Deployed reads
   wait while tsh runs (`kube::hold`), since an expired session's kubectl would start more
   browser logins.
7. Review round 2: `l` also carries the exec's `env` (`TELEPORT_HOME`) and `--insecure`. A fetch
   already reading when `l` starts is not held, a known limit: an empty-`context` row can show
   the other cluster for one refresh.

## States (a Deployed row, after this change)

| Row | Card and details | `l` in the popup |
| --- | --- | --- |
| tsh context, read fine | as today, no hint | offered |
| tsh context, logged out (timed out, `Active profile expired`, `executable tsh failed`) | `logged out? tsh kube login <cluster>` | offered |
| tsh context, another failure (`NotFound`) | the error, no hint | offered |
| another exec, a token, no user, a missing context | as today | dim, `not a Teleport context` |
| empty `context` | the current-context's cluster, as kubectl does | offered when that is a tsh context |
| kubeconfig unreadable or not JSON | as today, no hint | dim, `not a Teleport context` |
| demo (`uat` times out on a tsh context) | the hint, as today | offered; `l` reads `demo: tsh is not run` |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| the kubeconfig (`kubectl config view -o json`, every Deployed fetch) | no cluster on any row: no hint, `l` dim | the next fetch reads it again | read only; `tsh kube login` writes it (its current-context) |
| `tsh` the kubeconfig names | `tsh not found on PATH` in the footer | read at each fetch | runs with the user's own `tsh` profile and terminal |
| the active `tsh` profile | no profile: tsh logs in to the row's proxy | a row's `--proxy` other than the active profile's becomes the active profile after `l`, and stays (a known limit, review round 3) | shared with every `tsh` the user runs |
| kubectl's current-context | not read: left as tsh leaves it | put back after `l` when tsh changed it; a failed switch back is named in the footer | another program switching it during `l` is switched back too |

## Widths

`l  log in to Teleport · not a Teleport context` wraps over at most two lines in the popup like
every offer (`draw_manage`, a hanging indent); an environment named in CJK only changes the
popup title, which is cut as today.

## Outcome

- `S` then `l` on any Deployed row hands the terminal to `tsh kube login <cluster>`, run as the
  row's kubeconfig exec runs tsh: its binary, `--proxy`, Teleport cluster, `env` and
  `--insecure`. A row on no Teleport context shows `l` dimmed with `not a Teleport context`.
- The kubeconfig is read on every Deployed fetch; the card's login hint still shows only on
  logged-out rows.
- The k9s handover is now one handover for k9s and tsh (`Handoff`, `Opener::hand_over`); tsh
  gets the shell screen with the cursor shown.
- kubectl's current-context is put back after the login; Deployed reads wait while tsh has the
  terminal, and Deployed refreshes once it hands it back.
- Declined as known limits: a fetch already reading when `l` starts (round 2, widened in round
  4), and tsh left on the row's proxy (round 3).
- Skipped: nothing the request asked for.

## Hurdles

- `design` the first handover ran a bare `tsh` from PATH against the current profile and left kubectl on the cluster tsh switched to (round 1) → code
- `design` the handover hid the cursor and let background Deployed reads open extra SSO logins (round 1) → code
- `design` the exec's `env` and `--insecure` were not carried, so a login could succeed in the wrong profile home (round 2) → code
- `design` a fetch already reading when `l` starts is not held (rounds 2 and 4) → known limit
- `design` `tsh kube login --proxy` makes that proxy the active tsh profile (round 3) → known limit
- `ci` the macOS flake job was cancelled after 15 minutes without a step on the first push → none
