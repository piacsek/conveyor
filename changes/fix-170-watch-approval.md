kind: fix

- A watched pull request no longer waits forever beside a job waiting on an environment: failed checks in finished runs are rerun, and when the only failures left sit in a run held by an environment that awaits reviewers, the watch ends naming the waiting job.
