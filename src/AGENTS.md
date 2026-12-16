# src

The map of the binary and its library, and which guide holds the facts of each part. Rules and
working agreements are in the root `AGENTS.md`; read the guide of a directory before changing
anything in it.

## Layout

A map, not an inventory: what each file holds is in the code.

```
src/main.rs        CLI dispatch, config load, wiring
src/cli.rs         the subcommands and flags; hand-rolled, no clap
src/config.rs      the config; src/config/values.rs holds what a loaded value must meet
src/sources/       everything that reaches out to an external service (`gh`, `kubectl`, `argocd`, `newrelic`), and nothing else; `--demo` answers from src/sources/demo/
src/model/         parsing and judging what `gh`, `kubectl` and `newrelic` answer
src/app/           App, its modes, keys and actions
src/app/stages/    one type per stage behind the StageView trait; the one match from a Stage to its field is in src/app/stages/mod.rs
src/app/actions/   the `S` popup: src/app/actions/mod.rs is the machinery, one file per action; what a column offers is its stage's `menu`
src/ui/            drawing; src/ui/help.rs holds KEYS, which the README mirrors
src/changelog.rs   the bundled CHANGELOG.md and the rules a release entry must meet
src/open.rs        opening a URL, the clipboard and handing the terminal to k9s or tsh: the OS seam, not a service, so it stays out of src/sources/
src/refresh.rs     one fetcher thread per stage, one per tab for Main builds and Deployed
src/worker.rs      one thread per kind of request
```

## The guides

| File | What it holds |
| --- | --- |
| `src/sources/AGENTS.md` | GitHub and kubectl: API shapes and queries, the sha → pull request lookup (`Pulls`), the spawn lock, call logging, `gh` never inheriting the terminal, the kubectl deadline |
| `src/model/AGENTS.md` | check dedup (`newest_checks`, superseded runs, `overall`), merge-group run attach rules, deploy health rules, jobs parsing, lenient parsing |
| `src/app/AGENTS.md` | keys, `Esc`, the filter, the `S` popup and each action, failed write marks, jobs state (`age_jobs`, `jobs_needed`), refresh and follow-up, row order, open debounce, zoom, scroll |
| `src/ui/AGENTS.md` | cards, glyphs and icons, dialogs, the details, help and changelog panes, the footer, colours, how the screenshots are rendered |
