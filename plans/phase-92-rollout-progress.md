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
| caught up: generation observed, updated = desired = `status.replicas`, every ready pod available | today's | today's |
| `observedGeneration < generation` | `◐` | `rolling out U/D` |
| `updated < desired` | `◐` | `rolling out U/D` |
| `status.replicas > updated` (old pods still running) | `◐` | `rolling out U/D` |
| `available < min(ready, updated)` (inside `minReadySeconds`) | `◐` | `rolling out U/D` |
| fewer ready than updated at the current template (a crash loop) | today's | today's; the health line says why |
| any of the rolling states, stalled (`ProgressDeadlineExceeded`) or paused | today's | today's |
| a rolling state, the row failed to read (`✗`) or is syncing | `✗` or the spinner | `rolling out U/D` if the read had one |

## Decided

1. While rolling out, the marker is `rolling out U/D` and the gap and the age give way, as the
   issue's example shows; a card too narrow for it reads `U/D`, then nothing (the `◐` still
   says it), so the name stays whole as phase 91 decided.
2. `U/D` is `updatedReplicas` over `spec.replicas`, as the issue says, also while the generation
   is not yet observed (then `updated` still counts the old template, for the second or two
   before the controller catches up).
3. Stalled means the same `Progressing False ProgressDeadlineExceeded` that `health` reads, so
   the two cannot disagree. A paused Deployment (`spec.paused`, or `Progressing` with reason
   `DeploymentPaused`) is not rolling out either: nothing moves until someone resumes it.
4. The demo shows the rollout on staging, which already rolls out; its `↓1 · <age>` gives way,
   and prod's gap to staging stays.
5. `kind: feat`, as the issue says. No new key, no config key, no icon.
6. "Caught up with its spec" follows `kubectl rollout status`, not the issue's "fewer ready
   than desired" (review round 1): a ready shortfall at the current template is a crash loop or
   a scale-up, which kept a steady Deployment on `rolling out 3/3` forever and hid its `↓N`, and
   the issue's rule missed old pods still serving (`status.replicas > updated`) and pods ready
   but inside `minReadySeconds`. kubectl's own `available < updated` is narrowed to
   `available < min(ready, updated)`, since a crash-looping pod is unavailable too; that leaves
   the crash loop to the health line.

## Outcome

- `Rollout::rolling_out` gives `(updated, desired)` by `kubectl rollout status`'s rule (see
  Decided 6), and nothing when stalled or paused; the generations, `status.replicas` and
  `spec.paused` are parsed from the Deployment already read.
- `deployed_row` draws `◐` and `rolling out U/D` in place of the marker, then `U/D`, then
  nothing, so the name is never cut.
- Review round 1: the rule moved from the issue's ready count to kubectl's, paused Deployments
  stopped counting, a card too narrow for `U/D` drops it, and the e2e kubectl shims answer a
  finished rollout.
- Tests: `tests/parse_deployed.rs` (fixtures: mid-rollout, done, generation not yet
  observed, a crash loop, old replicas still running, inside `minReadySeconds`, paused),
  `tests/deployed_marker.rs`, a line in `tests/demo.rs`. The screenshots showing
  the Deployed column were rerendered; `docs/queue-health.png` was left out, its chart and read
  time drift with each render and phase 89 owns it; `docs/demo.gif` was not rerecorded, as in
  phase 91.

## Hurdles

- `test-seam` nextest stops at the first failure, so one break of the code showed only one of the tests that were green on their first run red; each was broken and run on its own with a filter → none
- `test-seam` The argocd e2e's kubectl shim answered a Deployment with no `updatedReplicas` or `readyReplicas`, which now reads as rolling out `0/1` and hid the `↓1` it waits for; only the full run with the ignored tests caught it, and the shim now answers a finished rollout → none
- `api-shape` The issue's "fewer ready than desired" read a crash loop at the current template as a rollout and missed old pods still serving; review round 1 moved the rule to `kubectl rollout status`'s → code
