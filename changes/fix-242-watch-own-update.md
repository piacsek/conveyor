kind: fix

- A watched pull request whose branch the watch updated waits for CI on the new head before merging, no longer gives up on an update that GitHub shows within a minute, and stops watching after an update made by hand.
