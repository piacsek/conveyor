kind: fix

- A watched pull request no longer waits forever beside a job waiting for an environment approval: failed checks in finished runs are rerun, and when the only failures left sit in a run held by the approval the watch ends, naming the waiting job.
