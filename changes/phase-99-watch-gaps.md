kind: fix

- A watch whose enqueue of a pull request behind its base fails says it could not be added to
  the merge queue, with GitHub's own reason (first line only) when GitHub refused it.
- A watch no longer adds a pull request back to the merge queue again, spending its retries, while
  GitHub still shows the kick it already answered.
- A watch on a hidden My PRs tab that ends because the pull request is already merged holds `u`
  and `t` back on that tab until it catches up.
- A merge queue refusal with text in parentheses is no longer misread as queued or not queued.
- A watched pull request whose failed check sits beside a job waiting for an environment approval
  gets its failed run rerun, or, when that job holds the failed run itself open for 30 minutes,
  stops being watched with a reason instead of waiting forever.
