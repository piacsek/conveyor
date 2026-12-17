# Phase 108: the chart popup's legend lists only the pods running now

## Context

Issue #279, written by the owner: after a few deploys in the hour, the chart popup of a Deployed
environment lists every pod that existed in the window (13 names after four deploys of a
two-replica service), and the six colours repeat, so the legend is long and hard to match to the
lines. The legend should name only the pods running now.

## Verified facts (2026-12-17, at `8b15be6`)

- `model::memory::parse` gives one `PodMemory` per pod, sorted by name, its samples sorted by
  `at` (the row's `beginTimeSeconds`); a minute a pod did not exist has no sample.
- `ui::memory` draws one dataset per pod in `COLOURS[index % 6]` by its place in that list, and
  its legend packs `━ <pod>` entries on lines, folding the ones past its rows into `+N more`.
- The demo answers three pods with a sample in each of the 60 minutes.

## Decided

1. Everything the issue asks: a pod is running when it has a sample in the latest minute (decision
   2 says how recent); each running pod keeps its own colour and `━ <pod>` entry; pods replaced during the
   window are drawn in dim grey and share one entry, `━ N replaced`; colours go to running pods
   only; no `replaced` entry when none was replaced; with no running pod every pod counts as
   replaced and the empty line is unchanged; memory and CPU alike.
2. A pod counts as running when its last sample's `beginTimeSeconds` is at or after the
   reading's own time (`MemoryRead::at`, when the answer landed; both Unix seconds) less 180 s.
   That covers the still-filling newest minute, which New Relic answers `null` for a live pod
   whose scrape has not landed, and one or two late scrapes (review round 1), and stays
   deterministic: no clock is read at draw time. Anchored on the read and not on the reading's
   newest sample (review round 2), so a reading nothing reported in lately (an environment scaled
   to 0, an agent that stopped) has no running pod: every pod is drawn grey and the legend is
   `━ N replaced` alone. A pod replaced in the last three minutes reads as running until then;
   accepted. A reading with no sample at all keeps its empty line.
3. Replaced pods are drawn before running ones, so a running pod's line is on top where they
   cross.
4. The `+N more` fold for running pods stays as it is when they overflow the legend rows.
5. Smallest options for what the issue leaves open:
   - The `━ N replaced` entry is packed after the running pods like any entry, its mark in
     `Color::DarkGray`, its text plain like a pod name.
   - Replaced lines are `Color::DarkGray`, the ANSI grey the cards already use for a draft or
     a pending check.
   - When the fold hides the `replaced` entry, `+N more` counts the pods it stands for, so the
     count stays a count of pods.
   - The order of running pods is the reading's (by name), as today.
6. The demo gains a pod replaced at minute 24 of the hour, so `docs/memory.png` and
   `docs/cpu.png` show the `replaced` entry and a grey line.

## States (the chart's legend and lines)

| State | Lines | Legend |
| --- | --- | --- |
| every pod running (no deploy in the hour) | one colour per pod, as today | `━ <pod>` per pod, no `replaced` entry |
| running and replaced pods | replaced in grey under the running ones, colours from the first running pod | `━ <pod>` per running pod, then `━ N replaced` |
| a live pod without a sample in the newest one or two minutes | its colour | `━ <pod>`, still running |
| a pod whose last sample began more than 180 s before the read | grey | counted in `━ N replaced` |
| a pod replaced within the last three minutes | its colour | `━ <pod>` until its last sample is more than 180 s before a read |
| one pod | its colour | `━ <pod>` |
| no running pod, samples ended more than 180 s before the read | every line grey | `━ N replaced` alone |
| no sample at all | none | `no samples in the last hour for container <deployment> in <namespace>`, as today |
| more running pods than the legend's rows hold | as above | `+N more` on the last line, as today; `N` counts the replaced pods when it hides their entry |
| more than six running pods | colours repeat from the seventh running pod | as above |

## Widths

| Popup inner width | Legend |
| --- | --- |
| 76 | running pods then `━ N replaced`, packed on lines |
| 24 (the narrowest chart) | one entry per line, a pod name cut from the left with `…`; `━ 11 replaced` fits whole (13 cells) |
| a CJK pod name | not possible: Kubernetes names are ASCII |

## Outcome

- The chart popup's legend names only the running pods, each in its own colour; pods replaced
  during the hour are drawn grey under them and counted on one `━ N replaced` entry, for memory
  and CPU alike. The demo replaces one pod, shown in `docs/memory.png` and `docs/cpu.png`.
- A pod is running when its last sample began within 180 s of the read (`MemoryRead::at`), after
  review rounds 1 and 2 moved the anchor from the reading's newest bucket.
- Review stopped at the owner's limit of 3 rounds with no must finding; its two should findings
  are left for later: #285 (running pods' colours reshuffle across re-reads) and #286 (a local
  clock ahead of New Relic greys running pods).
- Skipped: nothing the issue asked for.

## Hurdles

- `review-loop` "running" moved its anchor twice (the newest bucket, then 120 s of slack, then the read time), and the read-time anchor still left two findings at the round limit, filed as #285 and #286 → backlog
- `design` the issue's "latest minute of the reading" read as the newest bucket, which New Relic leaves `null` for a live pod until its scrape lands → code
