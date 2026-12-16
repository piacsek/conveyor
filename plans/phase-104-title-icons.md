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

## Hurdles
