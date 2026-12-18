# Phase 112: pull request details show the base branch and the pull request stacked under

## Context

Issue #295, written by the owner: the details pane of a pull request does not say which branch it
merges into, so a stacked pull request looks the same as one that targets `main`. A line under
`#N repo branch +/-` names the base branch and, when another open pull request owns that branch,
that pull request.

## Verified facts (2026-12-18, at `c29c633`)

- GitHub's `PullRequest.baseRefName` is the base branch's name; this repository's own #1 answers
  `main` (`gh pr view 1 --json baseRefName`), which is what `tests/fixtures/prs.json` now carries.
- `PrsStage` keeps one `Column<PullRequest>` per My PRs tab; `Column::all` holds every loaded row,
  filtered or not.
- Glyph widths, read with `fontTools` (cmap, advance equal to `M`): `⎇` U+2387 is missing from
  Menlo, SF Mono, DejaVu Sans Mono 2.37 and Cascadia Mono 2404.23 and one cell in FiraCode Nerd
  Font Mono; `←` U+2190 is one cell in all five.

## Design

- `baseRefName` joins `src/sources/queries/prs.graphql`; `PullRequest::base_ref` reads it.
- `PrsStage::parent_of(pr)`: the first open pull request of any loaded tab with the same
  repository whose head branch is `pr.base_ref`. No extra GitHub call.
- `pr_details` draws, as its second line, `base: <branch>`, then with a parent
  `  ← #N <title>`, the title cut with `…` to the pane's inner width.
- `nerd` puts U+F418 and a space before `base:` and U+F407 and a space before `#N`. `plain` draws
  no glyph before `base:`, since `⎇` is missing from four of the five fonts.
- The card does not change.
- The demo's `acme/webapp#4821` is stacked on a new `#4825` (`delivery-retry-policy`), placed
  after the open rows so the rows the screenshots select stay where they were.

## States

| Base branch | Loaded pull request with that head | Line |
| --- | --- | --- |
| `main` | none | `base: main` |
| a feature branch | open, same repository | `base: <branch>  ← #N <title>` |
| a feature branch | open, another repository | `base: <branch>` |
| a feature branch | merged or closed | `base: <branch>` |
| a feature branch | open, from a fork (`isCrossRepository`) | `base: <branch>` |
| its own head branch | itself | `base: <branch>` |
| a feature branch | open, in another My PRs tab | `base: <branch>  ← #N <title>` |
| a feature branch | not loaded | `base: <branch>` |

## Widths

| Pane | Line |
| --- | --- |
| 160 columns | whole |
| 60 columns | the parent's title cut with `…` |
| narrower than `base: <branch>  ← #N ` | the title is empty; the rest is clipped at the border like every other line |
| CJK title | cut by cells (`text::truncate`), never inside a character |

## Outcome

- A pull request's details pane carries `base: <branch>` on its second line and, when an open
  pull request of the same repository loaded in any My PRs tab has that branch as its head,
  `  ← #N <title>`, the title cut with `…` to the pane. `nerd` draws U+F418 and U+F407.
- `plain` draws no glyph before `base:`: `⎇` is missing from four of the five fonts checked.
- The demo stacks `acme/webapp#4821` on a new `#4825`; every screenshot showing My PRs and
  `docs/demo.gif` were rerendered.
- Skipped: nothing the issue asked for.

## Hurdles

- `test-seam` the demo paging e2e test counted five pull requests; the local runs skipped ignored tests, so only CI saw the sixth → none
- `review-loop` round 1 found that a fork's pull request matched by its head branch name, which lives in the fork, so `isCrossRepository` joined the query → code
- `tooling` `fontTools`, DejaVu Sans Mono and Cascadia Mono were not on the machine and had to be fetched into a scratch venv to check `⎇` → none
