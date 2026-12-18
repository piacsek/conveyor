# Phase 113: pull request details name who approved the pull request

## Context

Issue #297, written by the owner: the details pane says a pull request is approved but not who
approved it. The review line names the approvers.

## Verified facts (2026-12-18, at `048e4b7`)

- `src/sources/queries/prs.graphql` already asks for `reviews(last: 20, states: [APPROVED,
  CHANGES_REQUESTED]) { nodes { state author { login } } }`; nothing parsed it until now.
- `last: 20` returns the newest twenty in chronological order, so the last review of a login in
  the list is its latest one.
- A review's `author` is `null` when its account was deleted.

## Design

- `PullRequest::approvers`: each login whose latest review in the list is `APPROVED`, in the
  order of that review; a review without an author is skipped. No query change, no new call.
- `review_line` in `src/ui/details.rs`: under an `approved` decision with approvers,
  `review: approved by alice, bob  merge: <state>`; `nerd` puts U+F42E and a space before each
  name. Names are dropped from the end until the line fits the pane's inner width, the dropped
  ones shown as ` +N`; when no name fits, `review: approved +N`. `merge:` always stays.
- Any other decision, or no approver, keeps today's line.
- The card does not change.
- The demo's `acme/webapp#4821` is approved by `alice` and `bob`.

## States

| Decision | Approvers | Line |
| --- | --- | --- |
| approved | none | `review: approved  merge: clean` |
| approved | alice, bob | `review: approved by alice, bob  merge: clean` |
| approved | more than fit | `review: approved by alice, bob +2  merge: clean` |
| approved | the first does not fit | `review: approved +1  merge: clean` |
| review required | alice | `review: review required  merge: clean` |

## Outcome

- An approved pull request's details name its approvers on the review line, each after U+F42E
  under `nerd`; names that do not fit become ` +N` before `merge:`.
- Decided: approvers are named only under an `approved` decision, since "review required by
  alice" would read as a request to alice. A later pull request can show them under the other
  decisions too.
- Decided: when not even the first name fits, the line reads `approved +N`, not `approved by +N`.
- The demo's `acme/webapp#4821` names `alice` and `bob`; the screenshots and `docs/demo.gif`
  were rerendered.
- Skipped: nothing the issue asked for.

## Hurdles

- none recorded
