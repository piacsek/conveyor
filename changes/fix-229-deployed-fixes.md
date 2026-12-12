kind: fix

- A Deployed card older than the loaded Main builds counts only the merges it lacks on
  repositories that merge with merge commits, and its age is when the oldest of them landed.
- Counting how far an old Deployed build is behind main no longer asks GitHub for a file diff,
  waits longer after each failure instead of retrying every refresh, waits out a rate limit until
  GitHub resets it and then counts again, and counts again on `r` or once the oldest loaded build
  changes when GitHub did not know the commit.
- A Deployed card whose Teleport session has expired says `logged out? tsh kube login <name>` even
  when kubectl fails at once instead of hanging.
- A Recreate rollback reads as rolling out until its pods are available, and a scale-up from zero
  no longer reads as rolling out.
