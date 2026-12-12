kind: fix

- Merge queue health counts a kick even when a commit made while the pull request was queued is
  pushed after the kick, instead of reading it as removed otherwise and its later merge as one
  that skipped the queue.
- Merge queue health no longer waits for a rate limit that has already cleared after the clock
  was set back, and a limit met long ago no longer makes the next one wait up to 5 minutes.
- Merge queue health cleans up the temporary files a quit during a save left behind when you
  re-read a period with `R`, and sends no extra search when its cache folder cannot be written.
- In the merge queue health popup, the hint reads `t count` while the bars show the kick rate.
