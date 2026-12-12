kind: fix

- A watched pull request that falls behind a base without a merge queue has its branch updated by the watch, which keeps watching the new head and merges it once its checks pass.
