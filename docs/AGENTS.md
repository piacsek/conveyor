# docs

The screenshots, the recording, and the documentation rule in full. The root `AGENTS.md` keeps its
summary. `docs/process.md` holds the working agreements and `docs/known-limits.md` the accepted
limits.

## Documentation rule

`README.md` is minimal and holds only what a user needs, in this order and nothing else: the
banner `<img>` (it stands in for the h1; there is no `# ` heading), two sentences on what conveyor does, the one screenshot `docs/details.png` right below them (all
four columns with the details pane open), the one recording `docs/demo.gif` right below it, then `## Installation`, `## Dependencies` (what must
be installed and what each one is for, the optional Nerd Font included), `## Usage` (commands, the key
table, the default config), `## FAQ` (symptoms a user sees, each with its fix) and `## Development`. The key table mirrors `ui::help::KEYS` word
for word; `tests/readme.rs` fails when the README and the help view drift, when an image
other than the screenshot and the recording, a subsection or another section appears, or when the description grows past two
sentences (the help view is the single source: change `KEYS`, then the table). Feature depth, glyph meanings and data-source notes belong in the `AGENTS.md` files, not there.

**Every visible change to the main interface shows in `docs/details.png`**: a new or changed
card line, glyph, bar, title, column or footer element. Extend the demo fixture under
`src/sources/demo/` until the change appears on screen, rerun the screenshots, and commit the
image in the same pull request; a reviewer reports a missing or stale screenshot as a should.
Run `scripts/screenshots.sh --only <name>` (needs `brew install charmbracelet/tap/freeze`, Google
Chrome, and the FiraCode Nerd Font in `~/Library/Fonts`) with one `--only` per image the change
draws, and commit those images: the demo draws from a fixed clock there, so an image whose view
did not change comes out the same bytes and needs no sorting. `docs/details.png`
keeps the Nerd Font icons and `docs/plain.png` shows the default plain ones; how the script
renders them is in `src/ui/AGENTS.md`. Fixture SHAs look real (`8c1f2a7d…`), not `33333333`.
`docs/demo.gif` is recorded from `scripts/demo.tape` by `scripts/demo.sh` (needs `brew install
vhs`, Google Chrome and the same font) on the same demo data; rerun it when what it shows
changes, and a reviewer reports a stale recording as a should, like a stale screenshot.

Whenever behaviour changes, check that `README.md` is still true: a key, a default, a
subcommand, a config key. Do not add prose for a feature; if it needs explaining, the card or
the help view should carry it.
