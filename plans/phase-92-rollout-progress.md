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

| Deployment | Health | Glyph | Marker |
| --- | --- | --- | --- |
| updated, ready and observed caught up | any | today's | today's |
| `updated < desired` | not stalled | `◐` | `rolling out U/D` |
| `ready < desired` | not stalled | `◐` | `rolling out U/D` |
| `observedGeneration < generation` | not stalled | `◐` | `rolling out U/D` |
| any of the above | `rollout stalled` | today's | today's |
| any | the row failed to read (`✗`) or is syncing | `✗` or the spinner | `rolling out U/D` if the read had one |

## Decided

1. While rolling out, the marker is `rolling out U/D` and the gap and the age give way, as the
   issue's example shows; a card too narrow for it reads `U/D`, so the name stays whole as
   phase 91 decided.
2. `U/D` is `updatedReplicas` over `spec.replicas`, as the issue says, also while the generation
   is not yet observed (then `updated` still counts the old template, for the second or two
   before the controller catches up).
3. Stalled means the same `Progressing False ProgressDeadlineExceeded` that `health` reads, so
   the two cannot disagree.
4. The demo shows the rollout on staging, which already rolls out; its `↓1 · <age>` gives way,
   and prod's gap to staging stays.
5. `kind: feat`, as the issue says. No new key, no config key, no icon.

## Outcome

- `Rollout::rolling_out` gives `(updated, desired)` while updated or ready replicas are short of
  desired or `observedGeneration` is below `generation`, and nothing when stalled; both
  generations are parsed from the Deployment already read.
- `deployed_row` draws `◐` and `rolling_out`'s `rolling out U/D` in place of the marker, `U/D`
  alone when the name would be cut.
- Tests: `tests/parse_deployed.rs` (three new fixtures: mid-rollout, done, generation not yet
  observed), `tests/deployed_marker.rs`, a line in `tests/demo.rs`. The screenshots showing
  the Deployed column were rerendered; `docs/queue-health.png` was left out, its chart and read
  time drift with each render and phase 89 owns it; `docs/demo.gif` was not rerecorded, as in
  phase 91.

## Hurdles

- `test-seam` nextest stops at the first failure, so one break of the code showed only one of the tests that were green on their first run red; each was broken and run on its own with a filter → none
- `fixture-shape` The argocd e2e's kubectl shim answered a Deployment with no `updatedReplicas` or `readyReplicas`, which now reads as rolling out `0/1` and hid the `↓1` it waits for; only the full run with the ignored tests caught it, and the shim now answers a finished rollout → none
