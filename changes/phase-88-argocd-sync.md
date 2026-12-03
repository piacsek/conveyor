kind: feat

- `u` in the Deployed column's `S` popup syncs an environment that is behind main through its
  ArgoCD application, after one `y`. An environment opts in with `argocd_app` under its
  `[[repo.deploy.env]]`; the footer says what to do when ArgoCD cannot be reached, you are not
  logged in or the sync is refused.
