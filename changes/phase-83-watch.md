kind: feat

- Watch a pull request with `w` in the My PRs `S` popup: conveyor reruns its failed checks on each refresh, up to `prs.watch_retries` times (default 5), and stops by itself on a push, conflicts, requested changes, a merge or close, or a failed rerun. A watched card shows a cyan eye.
