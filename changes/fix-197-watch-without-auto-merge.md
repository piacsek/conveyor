kind: fix

- A watched pull request is merged by conveyor itself, without turning on GitHub's auto-merge, and its watch ends as merged however the pull request got merged.
- A watched pull request that falls behind a base without a merge queue has its branch updated by its watch, instead of waiting forever.
