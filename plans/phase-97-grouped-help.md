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

- Only `j`/`k` and the arrows scroll, and only while the box overflows; every other key closes,
  `Ctrl-d` included. The footer reads `j/k scroll · any other key returns` while it overflows,
  else `any key returns`, and a box that fits closes on `j`/`k` too, so the hint stays true.
- `?` keeps a line (`help`) under `OTHER`, so the README table still lists every key.
- Each column pads its keys to its own widest, so My PRs' two columns fit in 80 cells.
- `Esc` reads `close / clear / dismiss` (round 1) and `/` reads `filter`: `close / clear / dismiss
  error` would make My PRs one column at 80 cells (86 wide), so the shorter words stay.
- The legend words: My PRs `passed`, `failed`, `running`, `no checks`, `unknown`, `open`,
  `queued`, `draft`, `watched`; the queue's yellow `○` is `waiting` and its grey one (an entry
  with no run and no checks) `no checks`, Main builds' `○` is `queued`, both add `? unknown`;
  Deployed as the mock plus its health icons `⚠ warning`, `‼ alert`, `? pods not read` (round 1).
- The box width follows the key rows only, not the widest legend item (a round 1 nit): the
  widest item, `◐ behind or rolling out`, is 23 cells and the key rows are never narrower than
  34 (`Esc`'s 23-cell description after the 9-cell key column), so no legend item is clipped.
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
- Round 1 was clean; its nits were fixed in one commit without a new round: `? unknown` in
  every legend, the queue's grey `○`, Deployed's health icons, `Esc`'s `dismiss`, the footer
  hint only while the box overflows, and the tests' one assertion per line.

## Hurdles

- none recorded
