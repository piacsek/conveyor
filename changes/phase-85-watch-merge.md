kind: feat

- A watched pull request merges itself once its checks pass: watching turns auto-merge on where GitHub allows it, else conveyor merges it, or adds it to the merge queue, when it is green.
- A watched pull request in the merge queue stays watched, and is added back when failing checks kick it out, each time spending one retry.
