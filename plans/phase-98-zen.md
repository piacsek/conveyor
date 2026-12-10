# Phase 98: one key quiets the screen down to titles and failures (#230)

## Context

Issue #230, the owner's. A full screen of cards carries meta lines, merge lines and pending
checks that say nothing while everything is fine. `Z` toggles zen mode: every card keeps its
title line and its failures, spinners stop, and the footer's left side shows `☯` so the quiet
screen explains itself. Phase 94 is taken by the health cache (#207) and 95 was skipped, so this
is phase 98, the next free number; the branch keeps the name the orchestrator gave it,
`phase-94-zen`, and the fragment follows the branch.

## Verified facts (2026-12-10, at `27eb39b`)

- `ui::card::card` draws the title line (bar, glyph, icons, title, right figure) and one
  indented line per `rest` entry, each a `Vec<Span>` behind the bar and the indent.
- `pr_row` puts the failed-write mark, the meta line and `pr_checks` under the title; the checks
  line lists the unhappy checks failures first (`checks_failures_first`), failing ones red, and
  falls back to a dim `merge: <state>` or `checks: <state>` with none.
- `queue_row` draws the mark, two dim meta lines and the red failed job and step.
- `build_row` draws the number (or `run N`) and the age, then the title on a line of its own,
  the mark, the meta line and `build_jobs` (the worst job: red when failed, yellow when running,
  else dim).
- `deployed_row` draws the name and marker, then the mark, the busy word, the pull request,
  the author, a dim red error, the login hint, a health reason (red for an alert), pods not
  read, and the sha line.
- `App::spinner` turns the braille frame from `app.now`; the busy cards and the footer read it.
- `footer::draw_footer` draws the spinner, then the notice, the focused error, the filter or
  `refreshed …`, and on the right `demo` and `ui::logo`.

## Decided

Given by the issue and the orchestrator:

- `Z` toggles `App::zen`; it is off at launch and never saved. Tabs, zoom, the filter, details,
  the log and help are untouched.
- Each card keeps its title line; a Main builds card puts its title on it after the number. The
  meta line, the `merge:` line and pending checks go; a red line stays, and from a line mixing
  failing and pending checks only the failing ones.
- Spinners stop. The footer's left side is `☯` (U+262F, never followed by U+FE0F), then a
  notice, error or filter when one is up; `refreshed …` and the logo go, `demo` stays. One glyph
  under both icon sets.
- `Z` is listed in `ui::help::KEYS` and the README key table; `docs/details.png` does not
  change; a `shoot` line renders `docs/zen.png`.

Decided by the builder (the smallest option each time):

- One rule for every card: zen keeps the title line and, of the lines under it, each line that
  holds a red span, cut after its last red span. The checks line sorts failures first, so the cut
  drops the pending ones. That keeps the failed-write mark, the failed job and step, a Deployed
  error and a Deployed alert, all red; it drops the yellow running job and the dim lines.
- A busy card shows the first braille frame, still, in yellow; the footer shows `☯` and no
  spinner at all.
- `Esc` does not leave zen: only `Z` does, as the issue says.
- `Z` sits in `VIEW`, after `Esc`, reading `zen: titles and failures`; a rebind to `Z`
  (`[ui.keys]`) is refused like any key in use.

## Card states

| Card | State | Full card | Zen |
| --- | --- | --- | --- |
| My PRs | checks passing | title, meta, `merge: clean` | title |
| My PRs | checks failing | title, meta, red `✗ <check>` list | title, red list |
| My PRs | checks pending | title, meta, yellow `● <check>` list | title |
| My PRs | failing and pending | title, meta, `✗ a ✗ b ● c` | title, `✗ a ✗ b` |
| My PRs | merge line (`merge: blocked`) | title, meta, dim `merge: blocked` | title |
| My PRs | busy (a write in flight) | spinning glyph, word in meta | still yellow `⠋`, title |
| My PRs | failed write | title, red `! … failed: …`, meta, checks | title, red mark |
| Merge queue | run passing or running | title, two meta lines | title |
| Merge queue | run failed, job known | title, two meta lines, red job · step | title, red job · step |
| Main builds | passing | `#N`, title, meta, `N jobs ok` | `#N title` |
| Main builds | failed, job known | `#N`, title, meta, red job · step | `#N title`, red job · step |
| Main builds | running | `#N`, title, meta, yellow running job | `#N title` |
| Main builds | cancelled | `#N`, title, meta, sha | `#N title` |
| Main builds | no title | `run N`, meta, sha | `run N` |
| Deployed | at main | name and marker, pull request, author, sha | name and marker |
| Deployed | fetch error | name, mark `✗`, dim red error | name, dim red error |
| Deployed | health alert | name, `‼`, red reason, … | name, red reason |
| Deployed | health warning, login hint | name, yellow reason, login lines | name and marker |

## Text in narrow places

| Where | What zen draws |
| --- | --- |
| The narrowest column (inner width 34 at the default `min_column_width`, less when set lower) | the title line as today, cut with `…` by `card`; a Main builds `#N title` cut the same way; a red line cut as it is today |
| A CJK title | measured in cells (`display_width`), cut by `pad_right` without splitting a wide character |
| The footer on a narrow terminal | `☯` first, the notice after it, clipped by the paragraph at the left area's edge; `demo` keeps its place on the right |

## Outcome

- `Z` toggles `App::zen`. `draw_column` passes every card through `card::quiet` while it holds;
  `build_row` puts the title after the number; `App::spinner` stays on its first frame; the
  footer draws `☯`, then a notice, error or filter, and on the right only `demo`.
- `Z` is in `ui::help::KEYS` (`VIEW`, `zen: titles, failures`, 21 cells so the 80-cell help
  keeps two columns), the README key table and `config::IN_USE`.
- Tests: `tests/prs/zen.rs` (each card kind, the mixed checks line, the still spinner, the
  footer with a filter, a notice, nerd icons and the demo marker), `tests/prs/help.rs`,
  `tests/config.rs`; the `help_layout` snapshot gained the `Z` line. `docs/zen.png` is new and
  `docs/help.png` rerendered; `docs/details.png` is unchanged.
- `serde_json` is bumped from 1.0.151 to 1.0.157 in `Cargo.lock`: the required `audit` check
  failed on this pull request with three advisories published since `main` last ran it.

## Hurdles

- `process` the hand-off named phase 94, which #207 already holds; built as phase 98 on the branch `phase-94-zen` → none
- `tooling` `scripts/screenshots.sh` rewrote five images the change does not touch (pixels that follow the clock); only `help.png` and the new `zen.png` were kept → none
- `ci` the required `audit` check failed on three `serde_json` advisories (RUSTSEC-2026-0649, 0650, 0659) published after `main`'s last run; `Cargo.lock` takes 1.0.157 → code
