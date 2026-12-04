# Phase 97: the help is a centred box of grouped keys that explains the card glyphs (#222)

## Context

Issue #222, the owner's. `?` drew `KEYS` as one flat list in the top-left corner: paired keys
(`y/Y`, `L/H`, `r/R`) matched to meanings by position, no groups or colour, and the card glyphs
explained nowhere. One key per line and the headings need more rows than an 18-row terminal has.
Phase 95 is skipped on purpose (no sweep this run); issue #221 is built in parallel.

## Verified facts (2026-12-04, at `f44b7c0`)

- `draw_help` rendered `keys_for` through a `Paragraph` over the whole body and did not scroll;
  any key closed it (`Mode::Help` in `App::handle_key`).
- The changelog pane scrolls with `j`/`k` and the arrows, `draw_changelog` clamping
  `App::changelog_scroll` through `details::scrolled`.
- My PRs cards draw `glyph`, `pr_glyph` and `eye`; the queue `build_glyph` (or `glyph` without
  a run); Main builds `build_glyph`; Deployed picks `✓ ◐ ○ ✗` inline in `deployed_row`.

## Decided

Given by the issue and the orchestrator:

- Groups `MOVE`, `VIEW`, `OPEN`, `ACT`, `OTHER`, one key per line, keys bold, descriptions dim,
  headings in the accent; two columns when they fit, else one; the box as wide as its content
  and centred; a legend of the focused column's glyphs at the bottom.
- A box taller than the body scrolls with `j`/`k`; `q` and `Esc` close it from any position.
- `S`'s dim line of actions is left out: it is 73 cells and fits no layout.

Decided by the builder:

- Only `j`/`k` and the arrows scroll; every other key still closes, `Ctrl-d` included, so the
  "any other key returns" contract of the changelog holds and the footer says so.
- `?` keeps a line (`help`) under `OTHER`, so the README table still lists every key.
- Each column pads its keys to its own widest, so My PRs' two columns fit in 80 cells.
- `Esc` reads `close / clear` and `/` reads `filter`, as in the mock: the box stays two columns wide at 80 cells.
- The legend words: My PRs `passed`, `failed`, `running`, `no checks`, `open`, `queued`,
  `draft`, `watched`; the queue's `○` is `waiting`, Main builds' `queued`; Deployed as the mock.
- The title reads `Keys · <column>` (it was an em dash) with the changelog's `↑`/`↓`; the
  bottom border reads `? or Esc close` as in the mock.
- The README key table gains a Group column, the group named on its first row.

## Outcome

- `ui::help::KEYS` holds `(group, key, what)`; `draw_help` lays the groups out in one or two
  columns, centres the box, wraps the legend by item and scrolls through `App::help_scroll`.
- Tests: `tests/prs/help.rs` rewritten for the box, groups, styles, legends per column and the
  scroll at 80x18; wording updated in `tests/prs/tabs.rs`, `tests/titles.rs`, `tests/merge.rs`,
  `tests/changelog.rs`, `tests/builds/details_scroll.rs`, `tests/e2e/demo.rs`; the
  `help_layout` snapshot grew to 160x24 so it shows the legend; `tests/readme.rs` pins the
  grouped table. `docs/help.png` rerendered.

## Hurdles

- none recorded
