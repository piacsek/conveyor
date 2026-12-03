# Phase 92: a Deployed card says when its environment is rolling out (#182)

## Context

Issue #182, the owner's: the Deployed card reads its sha from the Deployment's pod template, so
it says `✓ at main` as soon as a sync applies the new image, while the old pods still serve.
While the Deployment has not caught up with its spec, the card's marker reads
`rolling out U/D` (updated over desired) and its glyph is `◐`, then both go back to today's.
Phase 90 is skipped on purpose; phase 89 is built in parallel.

## Verified facts (2026-12-03, at `001576b`)

- `Rollout` (`src/model/deployed.rs`) already parses `desired`, `updated` and `ready` from the
  `kubectl get deploy` JSON; `metadata.generation` and `status.observedGeneration` are in the
  same answer, so no new call.
- `deployed_row` (`src/ui/rows.rs`) draws the marker from `marker()`, which phase 91 shaped as
  `↓G <env> · ↓N · <age>` and shrinks before the name is cut.
- A failed Deployment read leaves `rollout` at `None` (`DeploySource::row` returns before it),
  and `keep_last_known` does not copy it, so a stale row never claims a rollout.
- The demo's staging already rolls out: `updatedReplicas` 1 of 2, a crash-looping new pod
  (`the_demo_staging_rolls_out_a_crash_looping_pod`). It needs no data change.

## States

| Deployment | Glyph | Marker |
| --- | --- | --- |
| caught up: generation observed, updated = desired = `status.replicas` = available | today's | today's |
| `observedGeneration < generation` | `◐` | `rolling out U/D` |
| `updated < desired` | `◐` | `rolling out U/D` |
| `status.replicas > updated` (old pods still running) | `◐` | `rolling out U/D` |
| `available < updated` (a pod starting, inside `minReadySeconds`, a Recreate) | `◐` | `rolling out U/D` |
| `available < updated` only, with a live current-template pod `health` flags as stuck (a crash loop) | today's | today's; the health line says why |
| a scale-down not yet observed (`updated > desired`) | `◐` | `rolling out D/D` |
| any of the rolling states, stalled (`ProgressDeadlineExceeded`) or paused | today's | today's |
| a rolling state, the row failed to read (`✗`) or is syncing | `✗` or the spinner | `rolling out U/D` if the read had one |

## Decided

1. While rolling out, the marker is `rolling out U/D` and the gap and the age give way, as the
   issue's example shows; a card too narrow for it reads `U/D`, then nothing (the `◐` still
   says it), so the name stays whole as phase 91 decided.
2. `U/D` is `updatedReplicas`, capped at `spec.replicas`, over `spec.replicas`, as the issue
   says, also while the generation is not yet observed (then `updated` still counts the old
   template, for the second or two before the controller catches up); the cap keeps a
   scale-down from reading `6/3` (review round 2). It can read `D/D` while old pods drain or
   pods become available, an accepted limit in `docs/known-limits.md`.
3. Stalled means the same `Progressing False ProgressDeadlineExceeded` that `health` reads, so
   the two cannot disagree. A paused Deployment (`spec.paused`, or `Progressing` with reason
   `DeploymentPaused`) is not rolling out either: nothing moves until someone resumes it.
4. The demo shows the rollout on staging, which already rolls out; its `↓1 · <age>` gives way,
   and prod's gap to staging stays.
5. `kind: feat`, as the issue says. No new key, no config key, no icon.
6. "Caught up with its spec" is `kubectl rollout status`'s rule: the generation observed,
   `updated == desired`, `status.replicas == updated` and `available == updated`. The issue's
   "fewer ready than desired" kept a steady Deployment with a crash-looping pod on
   `rolling out 3/3` forever, hiding its `↓N`, and missed old pods still serving (review
   round 1). A crash loop also leaves `available < updated`, so that one clause is excused by a
   live pod of the template's sha that `health` already flags as stuck (the same `failing`
   helper, not a second detection): a crash loop is health, not progress. Narrowing by counts
   instead (`available < min(ready, updated)`, round 1) said done while the last pod was still
   on its readiness probe and never showed a Recreate rolling out (review round 2).
7. Not fixed here: a steady Deployment with an unready pod, a scale-up or unread pods reading
   `rolling out N/N`, a template sha that cannot be read matching a pod's missing one, and a
   broken image reading `rolling out 1/2` until the progress deadline (#188).

## Outcome

- `Rollout::rolling_out(&pods)` gives `(updated, desired)` by `kubectl rollout status`'s rule,
  minus a failing current-template pod (Decided 6), and nothing when stalled or paused; the
  generations, `status.replicas` and `spec.paused` are parsed from the Deployment already read,
  and `health` and `rolling_out` share the `failing` pods helper.
- `deployed_row` draws `◐` and `rolling out U/D` in place of the marker, then `U/D`, then
  nothing, so the name is never cut.
- Review round 1: the rule moved from the issue's ready count to kubectl's, paused Deployments
  stopped counting, a card too narrow for `U/D` drops it, and the e2e kubectl shims answer a
  finished rollout.
- Review round 2: kubectl's `available < updated` came back whole, with the crash loop told
  apart by its pods; `updated` is capped at desired; the rule moved to `src/model/AGENTS.md`;
  the counts and the paused Deployment's missing hint went to `docs/known-limits.md`.
- Review round 3 closed the loop at the owner's round limit with no must left; its should
  findings are logged as #188, and `kind: feat` stays, as the issue sets it.
- Tests: `tests/parse_deployed.rs` (fixtures: mid-rollout, done, generation not yet
  observed, a crash loop, old replicas still running, inside `minReadySeconds`, paused, the
  last pod still starting, a Recreate, a scale-down not yet observed),
  `tests/deployed_marker.rs`, a line in `tests/demo.rs`. The screenshots showing the Deployed
  column were rerendered and `docs/demo.gif` rerecorded; `docs/queue-health.png` was left out,
  its chart and read time drift with each render.

## Hurdles

- `test-seam` nextest stops at the first failure, so one break of the code showed only one of the tests that were green on their first run red; each was broken and run on its own with a filter → none
- `test-seam` The argocd e2e's kubectl shim answered a Deployment with no `updatedReplicas` or `readyReplicas`, which now reads as rolling out `0/1` and hid the `↓1` it waits for; only the full run with the ignored tests caught it, and the shim now answers a finished rollout → none
- `api-shape` The issue's "fewer ready than desired" read a crash loop at the current template as a rollout and missed old pods still serving; review round 1 moved the rule to `kubectl rollout status`'s → code
- `design` Round 1 told a crash loop from a rollout by the counts alone, which also hid the last pod of a rolling update and every Recreate; round 2 told them apart by the pods `health` already reads → code
- `review-loop` Round 3 still found should-level gaps in telling a rollout from a health problem by status counts and pods; the loop closed at the owner's round limit and they went to #188 → backlog
