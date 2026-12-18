# Phase 113: pull request details name who approved the pull request

## Context

Issue #297, written by the owner: the details pane says a pull request is approved but not who
approved it. The review line names the approvers.

## Verified facts (2026-12-18, at `048e4b7`)

- `src/sources/queries/prs.graphql` asked for `reviews(last: 20, states: [APPROVED,
  CHANGES_REQUESTED])`, which nothing parsed. That list drops dismissed reviews, so an older
  approval resurfaced after a dismissed change request, and loses reviewers older than the last 20.
- `latestOpinionatedReviews` is GitHub's latest review per reviewer, a dismissal included; it
  replaces `reviews` in the query.
- A review's `author` is `null` when its account was deleted.

## Design

- `PullRequest::approvers`: the logins of the `APPROVED` nodes of `latestOpinionatedReviews`, in
  GitHub's order; a review without an author is skipped. No new call.
- `review_line` in `src/ui/details.rs`: under an `approved` decision, or none while no latest
  review requests changes (`PullRequest::changes_requested`), with approvers,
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
| none (no review required) | none | `review: —  merge: clean` |
| none (no review required) | alice | `review: approved by alice  merge: clean` |
| none, carol requests changes | alice | `review: —  merge: clean` |
| review required | alice | `review: review required  merge: clean` |

## Outcome

- An approved pull request's details name its approvers on the review line, each after U+F42E
  under `nerd`; names that do not fit become ` +N` before `merge:`.
- Decided: approvers are named under an `approved` decision, or none (a repository requiring no
  review answers `null`) while no reviewer's latest review requests changes, not under "review required" or "changes requested", since "review
  required by alice" would read as a request to alice.
- Decided: when not even the first name fits, the line reads `approved +N`, not `approved by +N`.
- The demo's `acme/webapp#4821` names `alice` and `bob`; the screenshots and `docs/demo.gif`
  were rerendered.
- Skipped: nothing the issue asked for.

## Hurdles

- `api-shape` the query's `reviews(last: 20, states: …)` hid dismissals and cut older reviewers, and a repository requiring no review answers a `null` decision; review round 1 found both, so `latestOpinionatedReviews` replaced it and a `null` decision names approvers too → code
- `review-loop` round 2 found that the `null` decision drew `approved` with no approver and hid a reviewer's request for changes; both now keep the plain line → code
