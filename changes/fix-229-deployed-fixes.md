kind: fix

- A Deployed card whose Teleport session has expired says `logged out? tsh kube login <name>` even
  when kubectl fails at once instead of hanging.
- A Recreate rollback reads as rolling out until its pods are available, and a scale-up from zero
  no longer reads as rolling out.
