# Phase 93: copy the changes an environment is missing, ready to paste in Slack (#183)

## Context

Issue #183, the owner's: answering "what's on UAT?" in Slack means opening GitHub and walking
the merges after the deployed sha by hand. `c` in the Deployed `S` popup copies them as
Markdown. Phase 92 is built in parallel by another builder.

## Decided

1. The merges are the Main builds above the deployed one (`Context::behind_main`), one line per
   sha, newest first: no new fetch.
2. A build with a pull request reads `[#N <title>](<url>) (<author>)` with the title and author
   Main builds shows: the pull request's, or the run's title and actor when only `(#N)` names it.
   A direct push reads `<title> (<sha8>)`, unlinked.
3. The header's `(3h)` is `Context::missing_since` (phase 91), left out when the build has no
   `created_at`.
4. `c` acts on the letter, like `k`: it writes nothing. The label is `copy missing`, short enough
   that a refusal fits the popup on one line for a short environment name.
5. No refusal for a row whose last read failed: its last known sha still names what it lacks.
6. Titles are not escaped for Markdown: a `]` in a title is left as GitHub has it.

## Outcome

- `S` in Deployed offers `c  copy missing`; the footer says `copied N merges <env> is missing`.
- Dim with `<env> is at main, nothing to copy` or `<env>'s build is not in Main builds`.
- The help's `S` line and the README key table name `copy`.
- Tests: `tests/manage/copy.rs`; `tests/prs/help.rs` and the help snapshot. `docs/help.png` and `docs/k9s.png` (the Deployed popup) rerendered.

## Hurdles

- none recorded
