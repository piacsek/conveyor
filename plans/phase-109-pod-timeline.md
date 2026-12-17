# Phase 109: the chart popup shows when each pod ran, grouped by deploy

## Context

Issue #280, written by the owner: the chart popup of a Deployed environment draws one line per
pod, but not when each pod started and stopped, nor which deploy it came from. `d` on the popup
splits it side by side: the chart on the left, a timeline of the pods on the right, over the
same window, built from the chart's own reading.

## Verified facts (2026-12-17, at `f3eb130`)

- `model::memory::parse` gives one `PodMemory` per pod, sorted by name, its samples sorted by
  `at`; `split_running` (phase 108) parts them into running (a sample at or after the read time
  less 180 s) and replaced, in that order.
- `ui::memory` colours running pods `COLOURS[index % 6]` by their place in the running list and
  draws replaced ones `Color::DarkGray`; the popup is at most 80 × 24, the chart needs 24 cells
  (`MIN_PLOT_WIDTH`) and 5 rows (`MIN_PLOT_ROWS`).
- A pod name is `<deployment>-<replicaset hash>-<pod suffix>`; the demo answered three running
  pods of `api-7c9d8b6f5` and one of `api-5f4e3d2c1` replaced at minute 24, both ReplicaSets from
  minute 0.
- `d` is free in `Mode::Memory`: `memory_key` reads only `Esc`, `q`, `r`, `h` and `l`.

## Decided

1. Everything the issue asks: `d` toggles a side-by-side split (chart left, pod timeline right,
   same window); one row per pod labelled with its name's last `-` part, a bar from its first to
   its last sample in its chart colour; pods grouped under their ReplicaSet hash (the name minus
   its last `-` part, then minus `<deployment>-` for the label); a group shows `▾ HH:MM`, its
   earliest sample, only when that sample is more than 180 s after the reading's first sample
   (review round 1: a group already there when the window starts was not deployed then, and the
   window clips its start; review round 2: a running group whose pods missed a scrape in the first
   minutes would read as a deploy, so the margin is phase 108's `RUNNING_WITHIN_SECS`); running pods (`split_running`) reach the latest minute,
   replaced ones end in `╸` and are dim; the chart's legend is hidden while the split is open;
   `d` again closes it; `h`/`l`, `r`, `Esc` unchanged; the hint and the help view list `d` (the
   README key table mirrors `KEYS`); no New Relic call of its own.
2. The split stays open across `h`/`l` and `r`; `Esc` (and `q`) close the popup, and the next
   popup opens without the split.
3. While the split is open the popup is as wide as the body allows, up to 160 columns (twice its
   usual 80); its height is unchanged. When its inner width cannot give the chart its 24 cells
   plus a timeline of at least 24 and the 3-cell separator (inner width under 51), the timeline
   shows full width in place of the chart.
4. Groups are ordered by their earliest sample, oldest first, a tie by hash (no deploy order is
   claimed for a tie, since groups starting within 180 s of the window's start show no time); pods
   inside a group by name. Rows that do not fit fold into a dim `+N more` last line, `N` counting pods.
5. Times are `HH:MM` local time, as the chart's axis labels.
6. Smallest options for what the issue leaves open:
   - The chart takes half the inner width less the separator, rounded down, and the timeline the
     rest; the separator is a blank, a `│` and a blank, from the resource line to the chart's
     last row.
   - The timeline's first line reads `Pods`, plain, on the resource line's row; then a dim axis
     line with the chart's three labels (first, middle, last minute) over the bars, a label left
     out where it would overlap; then the rows.
   - A group's header is its hash, plain, then ` ▾ HH:MM` when it started more than 180 s into
     the window; pod
     rows are indented two cells, and the bars start one cell after the widest pod label.
   - A replaced pod's bar is `DarkGray`, its label plain; a running pod's bar takes its chart
     colour (`COLOURS` by its place among running pods).
   - A pod name with no `-` is its own group and its own label; a ReplicaSet name not starting
     with `<deployment>-` is shown whole.
   - The bar of a pod with a single sample is one cell (`╸` when replaced).
   - `read at HH:MM:SS` spans the whole width under both halves.
   - Before the first answer, on a failure and with no sample, the popup is wide but shows the
     usual line across it: there is nothing to split.
   - The hint reads `h/l resource · d pods · r re-read · Esc close` whether the split is open or
     not, as the issue's mockup; the help view gains `d` · `chart pods` after `h l` ·
     `chart resource`.
   - The demo's newer ReplicaSet (three pods) starts at minute 22 and its older one (two pods) is
     replaced at minute 24 (review round 1), so `docs/pods.png` shows a real `▾ HH:MM`;
     `docs/memory.png` and `docs/cpu.png` show the same hour. A new `shoot pods` renders the
     popup with the split open.

## States (the timeline)

| State | Rows | Bars |
| --- | --- | --- |
| a group with running and replaced pods | its header, then each pod by name | running: first sample to the last column in its colour; replaced: first to last sample in `DarkGray`, ending in `╸` |
| every pod replaced (nothing reported for 180 s) | every group and pod | every bar `DarkGray`, ending in `╸` |
| one pod | one header, one row | the pod's bar alone |
| two deploys in the hour | the oldest group first, the second with `▾ HH:MM` of its first sample | the second group's bars start where its pods' first samples are |
| groups already there at the window's start (a stuck rollout, a canary) | by hash, none with `▾ HH:MM` | from the window's first column |
| a group whose earliest sample is 1 to 3 minutes after the reading's first (missed scrapes) | no `▾ HH:MM` | from its first sample |
| a group whose earliest sample is 4 minutes or more after the reading's first | `▾ HH:MM` of that sample | from its first sample |
| groups starting the same minute, more than 180 s into the window | by hash, each with `▾ HH:MM` | as above |
| more rows than the popup holds | the rows that fit less one, then a dim `+N more` | as above |
| narrow body (inner width under 51) | the timeline full width in place of the chart | as above |
| short body (under 5 chart rows) | the chart half reads `too short for the chart`; the timeline shows what fits with its fold | as above |
| no answer yet, a failure, no sample | no split: the usual line across the wide popup | none |
| `h`/`l` or `r` with the split open | the split stays; the reading line until the answer | the new reading's |
| `Esc`, then `S` `g` again | the popup opens without the split | none |

## Reads from outside conveyor

None: the timeline is drawn from the reading the chart already holds.

## Widths

| Body width | Popup | Shown |
| --- | --- | --- |
| 160 or more | 160 wide, inner 156 | chart 76 cells, separator, timeline 77 |
| 80 | 80 wide, inner 76 | chart 36, separator, timeline 37 |
| 55 (inner 51, the narrowest split) | 55 wide | chart 24, separator, timeline 24 |
| 54 or less | the body's width | the timeline full width in place of the chart |
| 28 (inner 24) | 28 wide | the timeline, labels and bars cut by the popup's edge |
| a CJK pod name | not possible: Kubernetes names are ASCII | |

## Outcome

- `d` on the chart popup splits it: the chart on the left without its legend, a timeline of the
  pods on the right over the same window, grouped by ReplicaSet, oldest first, a bar per pod from
  its first sample (to the last column while running, ending in a dim `╸` once replaced). The
  popup grows up to 160 columns while the split is open; under an inner width of 51 the timeline
  shows alone. It stays open across `h`/`l` and `r`; a new popup opens without it.
- A group shows `▾ HH:MM` only when its earliest sample is more than 180 s after the reading's
  first (phase 108's `RUNNING_WITHIN_SECS`), after review rounds 1 and 2.
- The hint, the help view and the README key table list `d` · `chart pods`. The demo's newer
  ReplicaSet now starts 22 minutes into the hour; `docs/pods.png` added, `docs/memory.png`,
  `docs/cpu.png` and `docs/help.png` rerendered.
- Review round 3 was clean.
- Skipped: nothing the issue asked for.

## Hurdles

- `review-loop` the `▾` deploy time was wrong twice (a start clipped by the window, then a missed first-minute sample) before it took phase 108's 180 s margin → code
