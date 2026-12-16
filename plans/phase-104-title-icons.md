# Phase 104: each column title starts with its own icon under Nerd Font icons

## Context

Issue #272, written by the owner. The four column titles are text only, so finding a column
means reading its title. Under `[ui] icons = "nerd"` each title now starts with an icon of its
own; under the default `plain` icons nothing changes.

## Verified facts (2026-12-16, at `3109562`)

- `columns::column_title` builds every column title: `titled` adds the count, ` !N` and ` ⚠`,
  `named` the custom `[ui.titles]` name and the repository or system.
- `column_title` feeds two places: the column's block title and the narrow layout's column bar
  (`draw_column_bar` in `src/ui/mod.rs`). The help header reads `help::column_name`, not it.
- Nothing measures `column_title`: the block and the bar's `Paragraph` cut it themselves, by
  cells, so a 1-cell icon only moves the rest of the title right by two cells.
- None of U+F47F, U+F238, U+F487 and U+F0C2 is drawn anywhere else in the UI.

## Decided

1. Under `nerd`, `column_title` prefixes its whole result with the icon and a space, so the icon
   comes before a custom title, a repository or system, a count, ` !N` and ` ⚠`.
2. The column bar of the narrow layout keeps the bare titles (`bare_title`), like the help
   header: it is a plain line with no fitting, so the 8 cells of four icons would cut the last
   title, its count, its `!N` and the focus marker sooner (review round 1).
3. The border gets the icon only when the bare title plus its 2 cells fits whole in the column's
   inner width (`display_width`); otherwise it draws the bare title as `plain` does, so the icon
   never pushes the count, ` !N` or ` ⚠` off the border (review round 2). A title already too long
   without the icon is cut as before.
4. `plain` adds nothing: a plain fallback would first need its width checked in the five fonts
   `src/ui/AGENTS.md` lists.

## Widths (`nerd`, default `min_column_width = 36`)

| Body width | Layout | Title | What shows |
| --- | --- | --- | --- |
| 160 | four columns, 40 each | `My PRs (1) ⚠` | `┌<icon> My PRs (1) ⚠─`, whole |
| 144 | four columns, 36 each | `Environments of the team api (1) ⚠` (34 cells, the inner width) | the bare title, whole, `⚠` included; no icon, which would need 36 |
| 144 | four columns, 36 each | a 20-character CJK custom title (40 cells) | no icon (too wide anyway), the title cut by the block at its inner width; the `┐` corner stays |
| 143 and under | the column bar | `Mine (1)`, `Line`, ... | `Mine (1) │ Line │ ...`, no icons, cut by the bar's width as before |

## Outcome

- Under `nerd` icons each column border title starts with its own icon: U+F47F for My PRs,
  U+F238 for Merge queue, U+F487 for Main builds and U+F0C2 for Deployed, before a custom title,
  the repository or system, the count, ` !N` and ` ⚠`. Under `plain` nothing changes.
- Round 1: the narrow layout's column bar keeps the bare titles (`bare_title`), like the help
  header, since it has no fitting; the README's Dependencies, config comment and FAQ name the
  new icons.
- Round 2: the border draws the icon only when the bare title plus its 2 cells fits the column's
  inner width, so the icon never pushes the marks off the border; a title too long without it
  is cut as before.
- Tests in `tests/titles.rs`: the four icons with a count and a warning, a custom title, the
  bare column bar, a title that fits only bare, and a CJK title too wide for its column.
- `docs/details.png` and `docs/demo.gif` show the icons; `docs/plain.png` did not change.

## Hurdles

- `review-loop` round 1 found the narrow column bar overflowing and the README missing the new glyphs → code
- `review-loop` round 2 found a title that only fitted bare losing its marks, the second width hole in the same mechanism, so the icon now shows only when the whole title fits → code
- `tooling` the CJK test first ran at a width that draws the column bar instead of the columns → none
