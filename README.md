<img width="2172" height="724" alt="Conveyor Visibility from PR to Production" src="https://github.com/user-attachments/assets/9f011a6e-00c1-4065-b32c-e56228bccec9" />

A terminal view of where your changes are: open pull requests, the merge queue, the last
main builds, and what each environment runs. One column per stage, one repo, one screen.

![conveyor: four columns and the details pane](docs/details.png)

![conveyor moving focus across the columns, opening the details pane and the S popup](docs/demo.gif)

## Installation

```sh
brew install piacsek/tap/conveyor
```

Or take a tarball from the [latest release](https://github.com/piacsek/conveyor/releases/latest)
(macOS arm64 and x86_64, Linux x86_64; each has a `.sha256` and a build-provenance
attestation), or build from source with Rust 1.98+:

```sh
cargo install --git https://github.com/piacsek/conveyor --locked
```

Or with Nix (Linux, Apple silicon), from the `stable` branch, which follows the newest release:

```sh
nix --extra-experimental-features 'nix-command flakes' profile install github:piacsek/conveyor/stable
```

## Dependencies

- [`gh`](https://cli.github.com), logged in (`gh auth login`); Homebrew installs it, the Nix flake
  does not (nor `git` or `kubectl`).
- `git`, to check a pull request out locally.
- `kubectl` with a working context, for the Deployed column only.
- `open`/`pbcopy` on macOS, `xdg-open`/`xclip` on Linux, to open links and copy URLs.
- Optional: [`k9s`](https://k9scli.io), for `S` then `k` on a Deployed environment, which
  opens k9s on its pods.
- Optional: [`tsh`](https://goteleport.com/docs/connect-your-client/tsh/), for `S` then `l` on a
  Deployed environment on a Teleport context, which logs in to its cluster again.
- Optional: the [`argocd`](https://argo-cd.readthedocs.io/en/stable/cli_installation/) CLI,
  logged in, for `S` then `u` on a Deployed environment that names its `argocd_app`, which syncs
  it when it is behind main.
- Optional: the [`newrelic`](https://github.com/newrelic/newrelic-cli) CLI, with a profile, for
  `S` then `g` on a Deployed environment that names its `newrelic_cluster`, which charts its
  pods' memory and CPU over the last hour; it needs `account_id` under `[newrelic]`.
- Optional: a [Nerd Font](https://www.nerdfonts.com) as the terminal font, for GitHub's pull
  request icons on the My PRs cards, the column title icons, the merge queue health lightbulb and the footer's cube with `icons = "nerd"`. Without it, conveyor draws plain
  Unicode only.

## Usage

```sh
conveyor           # the TUI, for the repository in the current directory
conveyor config    # print the effective configuration
conveyor log       # print the path of the log file
conveyor --demo    # made-up acme/* data: no gh, kubectl or config needed, nothing is changed
```

| Group | Key | Action |
|---|---|---|
| MOVE | `j k ↓ ↑` | select down / up |
| | `J K` | select a range down / up |
| | `h l` | focus column |
| | `Tab S-Tab` | next / previous tab |
| | `1-9` | nth tab |
| | `z` | zoom the column |
| VIEW | `d` | details |
| | `C-d C-u` | scroll details |
| | `L` | log of failed step |
| | `H` | merge queue health |
| | `h l` | chart resource |
| | `d` | chart pods |
| | `/` | filter |
| | `Esc` | close / clear / dismiss |
| | `Z` | zen: titles, failures |
| OPEN | `p` | the pull request |
| | `b` | the build |
| | `y` | copy pull request URL |
| | `Y` | copy build URL |
| ACT | `S` | manage the row |
| | `r` | refresh focused |
| | `R` | refresh all |
| OTHER | `c` | changelog |
| | `?` | help |
| | `q` | quit |

Keys act on the focused column; `?` shows what `p` and `b` open there. Narrow terminals
show one column at a time, named in a bar on top.

Configuration is `~/.config/conveyor/config.toml` (`$XDG_CONFIG_HOME` and `CONVEYOR_CONFIG`
are honoured). Every key is optional, unknown keys and values out of range are an error, and these
are the defaults:

```toml
[prs]
query = "is:pr is:open archived:false (author:@me OR assignee:@me)"
limit = 20                    # 1 to 100
refresh_secs = 60             # 5 or more, like every refresh_secs
merge_method = "squash"
update_method = "merge"
background_tabs = true        # every My PRs tab refreshes on the interval, not only the one shown
watch_retries = 5             # how often a watch reruns failed checks or updates a behind branch before it gives up

# [[prs.tab]]                 # optional, instead of query; one My PRs tab each
# name = "review"
# query = "is:pr is:open review-requested:@me"
# limit = 10                  # optional, 1 to 100; falls back to [prs].limit

[ui]
min_column_width = 36         # 0 to 16383
details_percent = 40          # 1 to 99
icons = "plain"               # or "nerd": pull request and column title icons, a lightbulb and a cube, needs a Nerd Font

[ui.keys]
next_tab = "tab"              # one character, "tab", "shift-tab" or "ctrl-a" to "ctrl-z"
previous_tab = "shift-tab"

[ui.titles]                   # optional; each key renames its column, the repository or system still follows
# prs = "Mine"
# queue = "Queue"
# builds = "Main"
# deployed = "Envs"

[[repo]]                      # optional; default is the repository of the current directory; one tab each in Merge queue and Main builds, switched together (the queue on the first one's refresh_secs)
name = "owner/name"
path = "~/projects/name"      # optional; the local clone `S` then `c` checks a pull request out in
main_workflow = "CI/CD"       # workflow name or file, e.g. ci.yml
# branch = "main"             # optional; the branch Main builds reads, default the repository's default branch; repeat a [[repo]] to follow another
# merge_method = "rebase"     # optional; how `S` merges this repository's pull requests, default [prs].merge_method
builds = 10                   # runs shown in the Main builds column, 1 to 100
refresh_secs = 30             # 5 or more

[[repo.deploy]]               # optional, repeatable on any [[repo]]; one Deployed tab each, in config order, switched on their own
system = "api"                # the tab's name; with several deploys each needs its own
refresh_secs = 120            # each deploy is read on its own interval

[[repo.deploy.env]]           # one or more
name = "staging"
fetcher = "kubectl"           # the only fetcher so far
context = "my-staging-context" # optional; kubectl's current context
namespace = "api"             # optional; the context's namespace
deployment = "api"
# argocd_app = "api-staging"  # optional; the ArgoCD application `S` then `u` syncs when it is behind main
```

## FAQ

**A box, a `?` in a box, or a blank square shows on a card before its `#number`, before a
column title, before `Insights` in merge queue health, or before `conveyor` in the footer.**
That is the pull request icon, the column's icon, the lightbulb or the cube of
`icons = "nerd"`, a Nerd Font glyph, drawn by a terminal font that lacks
it; the footer's cube needs Nerd Fonts v3 or later. Set the terminal's font to a Nerd Font (for example
`brew install --cask font-fira-code-nerd-font`, then pick "FiraCode Nerd Font"), or set
`icons = "plain"` under `[ui]` (the default) to draw plain arrows, `*` and `▪─▪─▪▸` instead.

**conveyor ignores my config and the footer names the config file.** The config does not load,
so conveyor started on the defaults; the footer names the key or value that is wrong and, for a
value out of its range, what to write instead. A `refresh_secs` below 5, which earlier versions accepted, is one: write 5 or
more. `conveyor config` prints the same message, and prints the config once it is fixed.

## Development

```sh
scripts/gates.sh          # fmt, clippy, tests, tmux e2e tests
scripts/dev-install.sh    # the working tree as ~/.local/bin/conveyor-dev
scripts/ship.sh "message" # fmt, scrub, commit, push, draft PR (--full: gates, dev-install first)
```

Guidelines live in `AGENTS.md`.
