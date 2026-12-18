# src/ui

What is drawn: cards, glyphs and icons, dialogs, the details, help and changelog panes, the footer, colours. Rules and working agreements are in the root `AGENTS.md`.

## Cards and glyphs

- **A build card is four lines**: the number (or `run N` when no pull request is known) with
  the age on the right, then the **title on a line of its own**, then the meta line, then the
  jobs line. The title used to share the first line with the number and the age and was the
  part that got clipped — the one thing on the card you cannot reconstruct from the others.
  Row `n` therefore starts at screen line `1 + 4n`; tests that index a card's lines and any
  test asserting a third card need a terminal taller than the 12-row default.
  It costs density, deliberately: `List` drops an item that does not fully fit, so a card needs
  **four whole rows** — a Main builds pane under 6 rows draws a title over an empty body, and
  the last card of a full column vanishes whole rather than half-drawn. The bold that marks the
  selection moved with the title (`card()` only bolds its first line, which is now just the
  number), so `build_row` styles the title line itself.
  An empty `display_title` renders no title line at all rather than a blank one inside the
  card.
- **A cancelled run blames nobody.** GitHub marks the jobs a cancellation killed as failed, so
  a cancelled card used to carry a red `✗ <job> · <step>` line for work that never actually
  failed. `build_jobs`/`failed_job` drop the job line when the run is `Cancelled` and fall back
  to the sha; the details pane still lists every job, where the conclusions are stated as facts
  rather than as a headline.
- **`⊘` means cancelled, everywhere.** `build_glyph` gives `BuildStatus::Cancelled` its own
  glyph; the grey `-` stays for a *skipped* check (`conclusion_glyph`), which is a different
  fact. Never collapse the two: a cancelled run is work that was stopped, a skipped check is
  work that was never required.
- **Cards, not rows.** `ui::card(selected, glyph, title, right, rest, width)` renders a title
  line (`▌`/space, glyph, bold-when-selected title padded, right-aligned figure) plus one
  indented line per `rest` entry, each a `Vec<Span>` so a line can be dim, red or a mix. The
  cyan `▌` is drawn on **every** line of the selected card, so it reads as the card's left
  edge; that, the bold title and the focused column's border is the whole highlight. **The bar
  and the focused column's border share one accent**, `style::ACCENT` (cyan), so the eye finds
  the focused column before the card: the titled block draws it, and with tabs the block below
  the tab bar redraws those edges with no style, so they keep it; the title keeps its default colour (`fg(Color::Reset)`, or it would
  inherit the border's) and the unfocused columns, panes and dialogs keep the plain border.
  **Only the focused column draws the bar**:
  `draw_list` takes `focused` and filters `column.list.selected()` on it, so four cards never
  look selected at once. The unfocused column keeps its selection (and the list keeps it in
  view); it just does not paint it. No background, no reverse video: the
  user asked for a minimal one, twice. A
  per-stage row fn builds them (`pr_row`, `queue_row`, `build_row`, `deployed_row`) and
  `draw_list` wraps each in `ListItem::new(Text::from(lines))` with no `highlight_symbol`:
  the bar is drawn by the card from `Some(i) == column.list.selected()`. Cards carry what a
  browser trip would otherwise cost: the unhappy checks, the failed job and step, the
  deployed sha. Prefer adding a line there over adding one to the details pane. Deployed cards
  go further: one field per line rather than a joined-and-truncated `meta()`, the PR title
  before the author, wrapped with `text::wrap` over at most `DEPLOYED_TITLE_LINES` lines. Card
  height varies per row; the list widget handles it.
- **A range selection paints every selected PR card with the bar** (#300): `card::chosen`
  swaps each line's first cell for the cyan `▌`, and the cursor's first line for `▶`, so the
  cursor still shows inside the range; the My PRs title gains `N selected` on the right.
- **A PR card names at most two unhappy checks, then `+N`** (#232): `pr_checks` counts every
  check it does not name, those cut for width included, in the colour of the worst hidden one,
  and reserves room for `+N` by cutting the first name, since a partitioned suite filled the line.
- **A Deployed card's marker drops its gap first, then its age, never `↓N`** (#176), except while
  rolling out (#182): the name
  says which environment the card is, so the marker shrinks before it is cut.
- **A hot Deployed card warns on its title row** (#283, `plans/phase-111-hot-card.md` holds the
  states): each resource of the current ReplicaSet at 85% or more of its limit, `CPU 97%` and
  `Mem 88%` (under `nerd` the icon in place of the label), two spaces apart, three before the
  marker, in the pod usage's bands (`ui::usage::warnings`). `rows::fit` shrinks the marker
  first (gap, then age, or `rolling out` to the counts), then keeps the higher resource, then
  drops the warning, then falls back to the marker alone, so the name and `↓N` stay whole.
- **While its Deployment rolls out, a Deployed card reads `◐` and `rolling out U/D`** (#182),
  updated (capped at desired) over desired, in place of its marker, then `U/D`, then nothing, so
  the name stays whole. When it rolls out: `Rollout::rolling_out` in `src/model/AGENTS.md`.
- **A PR card carries a pull-request icon** after its check glyph, picked by `[ui] icons`
  (`config::Icons`): `pr_glyph` gives green for an open pull request, yellow once it has a
  merge queue position and grey for a draft, so the meta line no longer says `draft`. The
  default `plain` draws `↑`, `→` and `≈`: one cell wide in Menlo, SF Mono, DejaVu Sans Mono,
  Cascadia Mono and FiraCode (checked in the font files, phase 50), and unlike any check,
  deploy or selection glyph. `nerd` draws GitHub's octicons U+F407, U+F4DB (git-merge-queue)
  and U+F4DD, the watch's eye U+F441, the merge queue health lightbulb U+F0EB and the footer's
  cube U+F01A8 (`md-cube_send`, which needs Nerd Fonts v3: v2 lacks the supplementary-plane
  Material Design range), and the column titles' U+F47F (git-compare), U+F238 (train), U+F487
  (package) and U+F0C2 (cloud), and the pod usage's U+F0E7 (`nf-fa-bolt`, CPU) and U+F035B
  (`nf-md-memory`, Mem), and the details pane's base line U+F418 (`nf-oct-git_branch`) and its approvers' U+F42E (`nf-oct-check`), the only Nerd Font glyphs in the UI: a terminal without a Nerd Font draws a box
  there, which the README's FAQ says. There is no detection, since a terminal cannot tell
  whether its font is a Nerd Font. `card()` takes its icons as a list, each two cells; Deployed
  passes its health icon, the queue and Main builds none. A watched pull request adds a cyan
  (`style::ACCENT`) eye after its icon (`style::eye`): `◉`, or the octicon U+F441 under `nerd`,
  never the emoji, whose width differs between terminals.
- **`Z` quiets every card to its title line and its failures (zen, #230).** While `App::zen`
  holds, `draw_column` passes each card through `card::quiet`: the title line stays and, of the
  lines under it, only a line holding a red span, cut after its last red span, so the failed
  job and step, failing checks (sorted first, so the pending ones fall off), the failed-write
  mark and a Deployed error or alert stay. A Main builds card puts its title after its number
  (`build_row` with `zen`). `App::spinner` returns its first frame, so nothing turns. The footer
  draws `☯` (U+262F, one cell, under both icon sets, never followed by U+FE0F, which makes it an
  emoji of varying width), then the notice, error or filter, and on the right only `demo`. Zen
  is off at launch, only `Z` leaves it, and it changes no tab, zoom, filter, details, log or
  help, which still show everything.
- **A card's `#N` is a terminal hyperlink (OSC 8).** After the list is drawn, `draw_list` asks
  `ui::link::link` to find the card's `#N` in the frame buffer, inside that card's own lines,
  and rewrites each of its cells as `ESC ] 8 ; id=<x>-<y> ; <url> ESC \ <char> ESC ] 8 ; ; ESC \`
  with `CellDiffOption::ForcedWidth(1)`, so ratatui counts the cell as one column whatever the
  escape measures. One cell per character, not the whole number squeezed into the first cell:
  every cell stays self-contained, so a partial redraw, a popup drawn over half a number and
  the `TestBackend` all see whole cells. The shared `id` is what makes a terminal underline the
  whole number on hover rather than one digit; it is the number's screen position, so two cards
  never share one. The terminal does the rest (hover, click; Cmd-click in iTerm2): conveyor
  captures no mouse, so text selection is untouched, and a terminal without OSC 8 ignores the
  sequence. The text and the style of the card do not change, so no snapshot or screenshot
  does. **The URL is written to the terminal raw, so `linkable` is the guard**: only an
  http(s) URL (`open::web_url`) made of printable ASCII without a space becomes a link; an
  escape or a control character in a URL would otherwise reach the terminal. The URL of each
  row is the one `p` opens (`Build::pull_request` for a main build, which falls back to the
  `(#N)` of a squash title). A number cut by `…` on a narrow card gets no link. Not linked:
  the `#N` in the details pane, dialogs and footer, and every `#N` in the demo (`app.demo`),
  whose `acme/*` URLs are made up: the terminal would open them past `DemoOpener`.
- **A busy PR or queue card spins.** While a write started on a pull request is in flight
  (`App::write_on`, which finds a write sent from either My PRs or the queue, so both cards of
  the pull request spin while `S` refuses on either), its card draws the footer's braille frame (`App::spinner`) in yellow in
  place of the check glyph, and its meta line starts with the action word (`Write::word`:
  `marking ready…`, `converting to draft…`, `merging…`, `updating…`, `rerunning…`,
  `checking out…`, `closing…`, `moving to the front…`, `removing from the merge queue…` (a
  removal sent from the queue; from My PRs it is `leaving the merge queue…`), and the auto-merge
  and merge queue ones), first so a narrow card
  keeps it. `draw_column` looks the word up per visible row before `draw_list` borrows the
  column. The card goes back to its check glyph when the result lands. A Deployed card spins
  the same way during a sync, with `syncing…` on a line of its own under the mark. Main builds cards do
  not spin; a rerun there shows its progress in the footer only (a failed one marks the card,
  see the next bullet).
- **A failed write leaves a red line on its card.** `pr_row`, `queue_row`, `build_row` and `deployed_row` take the row's
  `Failure` (`App::failure_on`, looked up per visible row in `draw_column` like the busy word)
  and draw `! <action> failed: <reason>` in red, its whitespace runs (a multi-line gh error
  included) collapsed to one space and cut with `…`, as the line right under the
  title: the second line of a pull request card, the line after the title line of a build
  card. The card grows by that line; the check glyph and the rest are unchanged. With the
  marked card selected, the details pane starts with `<action> failed at HH:MM:SS: <reason>`
  in red, wrapped over the pane's width with nothing cut (`App::selected_failure`, `text::clock`
  with `utc_offset_secs`). A write that timed out (`Failure::unanswered`) did not fail, it may
  have happened: its line says only that (`! may be merged`, at most 25 characters, whole at
  every supported width), and its details line carries the rest, `<action>: <what may have
  happened>; <program> did not answer within 60s (no answer by HH:MM:SS)`, the program `gh`
  or `argocd` (`Unanswered::program`), the time being when
  conveyor gave up, never worded as when the write was sent. The column title counts marks after the row count, before the
  `⚠`: `My PRs (5) !1`. The count covers every row of the column, rows hidden by the filter
  included, like the `/total` half of the title. `bare_title`, the title without its icon, feeds the column bar of the narrow layout too, so
  a mark behind it still shows. With My PRs tabs, `!N` counts the marked rows of the active tab. No mark, no suffix. What marks and what clears: see
  `src/app/AGENTS.md`.
- **My PRs counts what its search matches.** Its title reads `issueCount` (`PrsStage::total`),
  not the rows loaded, so `My PRs (46)` while 20 show; with a filter it reads `(visible/loaded)`.
  While an ask for more waits, a dim `loading <a>–<b> of <total>…` closes the last card, `a` the
  row after the loaded ones and `b` a page further, at most the total, cut to the card width.
- **A column's name comes from `[ui.titles]`, else the fixed one.** `help::column_name` is the
  one source for the column border, the narrow layout's bar and the help header; with a repo or
  system known, `column_title` puts it after the custom name, or after the short fixed one
  (`Queue`, `Main`, `Deployed`) when none is set.
  Under `nerd` icons, `column_title` puts the column's icon and a space before all of it for the
  border, only when the bare title plus those 2 cells fits the column's inner width (else it
  draws the bare title), since the icon would push the title's marks off the border; the column bar (`bare_title`) and the help header get none, since the bar has no
  fitting and 8 more cells would cut its last title and its marks. `plain` adds nothing, since a
  plain glyph's width was never checked in the five fonts above.
- **A pull request's details carry its base branch on their second line** (`base_line`):
  `base: <branch>`, then `  ← #N <title>` when another open pull request of the same
  repository, not from a fork, loaded in any My PRs tab, has that branch as its head (`PrsStage::parent_of`), the title cut
  with `…` to the pane. `nerd` puts U+F418 before `base:` and U+F407 before `#N`; `plain` draws no
  glyph there, since `⎇` U+2387 is missing from Menlo, SF Mono, DejaVu Sans Mono and Cascadia Mono.
- **An approved pull request's review line names its approvers** (`review_line`, #297):
  `review: approved by alice, bob  merge: <state>`, each name after U+F42E under `nerd`. Names
  that do not fit the pane become ` +N` (no name fits: `approved +N`), so `merge:` always shows. Only
  under an `approved` decision, or none (a repository requiring no review answers `null`) while
  no reviewer's latest review requests changes, since "review required by" would read as a request.
- **No URLs in the details pane.** Every line there is text a person reads: the checks, the
  jobs, the sha, the pull request. A URL is 60 columns of noise nobody retypes, and both keys
  that need one (`b`, `p`) already hand it to the browser. `y`/`Y` copy them.
- **Colors** come from the ANSI palette so terminal themes apply. Do not hardcode hex. The one
  exception is the pod usage's orange, `Color::Indexed(208)` of the 256-colour palette, since the
  ANSI palette has no orange and the four bands need one between yellow and red.
- **Each pod row of the Deployed details pane has its usage on the line under it** (`usage.rs`,
  #282, `plans/phase-110-pod-usage.md` holds the states), before its `last exit` and waiting
  line, so a narrow or zoomed pane never clips it (#293): two spaces of indent, under the pod
  name, then `CPU N%  Mem N%`, each segment (under `nerd` its icon, a space, then the label) in its band's
  colour on the whole percent shown: under 70 green, under 85 yellow, under 95 `Indexed(208)`,
  else red; CPU past 100 shows as is. Before the answer, for a pod missing from it or with a
  `null` value, after a failure, and for an environment the chart could not read (no
  `newrelic_cluster`, account or namespace), the segment reads a dim `CPU –` or `Mem –`; a
  failure puts nothing else on the pane, since the usage is a glance and the chart shows errors.
  The chart popup's resource line puts the same icons before `Memory` and `CPU` under `nerd`.
- The Deployed row glyphs (`✓`, `◐`, `○`, `✗`): see the Deployed bullet in `src/sources/AGENTS.md`.
- The deploy health icons (`⚠`, `‼`, `?`) and the rules behind them: see `src/model/AGENTS.md`.
- A queue card whose run speaks for the entry: see `src/model/AGENTS.md`.

- **The tab bar.** A column with two tabs or more (`StageView::tab_names`: My PRs, Merge queue,
  Main builds and Deployed) takes one line inside its block, above the cards: the names joined by ` │ `, the active one
  bold and reversed like the narrow layout's column bar, the others dim (`columns::tab_bar`).
  A tab `StageView::tab_struck` answers for (Merge queue: a repository GitHub answered has no
  merge queue) is also crossed out, active or not, which keeps the bar's width; the builds bar
  strikes nothing. The queue column then reads a dim `no merge queue` with no count in its title.
  Before a tab's first answer the Merge queue and Main builds titles name its configured repository,
  and the Deployed title its configured `system`.
  `draw_column` draws the block, the bar on its first inner line, and the list below it in a
  block with no top border, so the cards, widths and links work as in any column. When the
  names do not fit, tabs before the active one are dropped behind a leading `… │ ` until it
  fits, keeping room for ` │ …` while tabs follow the active one, and the bar is cut after it
  with `…`; a bar that fits whole drops and cuts nothing (`tab_line`, shared with the health
  popup's period bar). One tab draws no bar, so a config without
  `[[prs.tab]]`, with at most one `[[repo]]` and at most one `[[repo.deploy]]` looks as it did. In the narrow layout the column bar (`draw_column_bar`, named
  so that "tab" means only this) stays on top and the tab bar sits inside the column below it.

## Dialogs, panes and the footer

- **Every sensitive write asks in one dialog.** `ui::dialog::draw_confirm` draws over the body
  while `Mode::Confirm`, centred over the whole body (the details pane included, so an open pane
  never squeezes it), at most 56 columns inside and 2 off each edge: `Clear`, a
  bordered `Confirm` block, the question (`Pending::{Merge, UpdateBranch, Status, Watch, Sync}`) wrapped over at most 3 lines (cut with `…` before the
  `?`), a blank line and the dim `y confirms · any other key cancels`, wrapped over 2 lines on a
  narrow body rather than cut. A question with a consequence (`dialog::warning`, the jump's
  rebuilt merge groups, what a watch will do with `prs.watch_retries` and `prs.update_method`) puts it below the question after a blank line, wrapped whole, never
  cut: the question leads with the verb and the target, so only the title is cut. `draw_manage` draws the `S` popup with the same geometry: each
  offer wraps over at most 2 lines with a hanging indent, and nothing else: no hint line (the
  user called it pollution; the dim reasons already explain the popup). On a short terminal the popup's bottom is clipped. The footer carries no
  prompt, only the usual notice or refresh age underneath; it used to hold the question and was
  easy to miss. A new sensitive action adds a `Pending` variant and an arm in `dialog::question`. The question
  names the pull request the way the popup title does (`PrsStage::label`): `#N`, or `infra#N`
  while the active My PRs tab lists more than one repository (`me/webapp#N` when two of them
  share a short name). Widths are terminal cells, not characters: `text::display_width`
  measures, and `truncate`, `wrap`, `pad_right` and `take_width` cut, so a CJK character or
  an emoji counts two and a wide title ends inside the dialog. A cut never splits an emoji from
  its selector (`♻️`) or a joined emoji (`👨‍👩‍👧`).
- **The merge queue health popup** (`health.rs`) is centred over the body, at most 80 × 30:
  the period bar (`columns::tab_line`, shared with the tab bar: active bold and reversed, the
  periods before it dropped behind `… │ ` and the rest cut with `…` when the six do not fit),
  then the reading. Loading is harbour's patch
  (`█▓▒` in the accent over dim `░`, one cell per 250 ms tick) above `reading pull requests…
  N/M` (`waiting for GitHub's rate limit… N/M` while a page waits out the limit); a failure is red `could not read: <reason>`, wrapped. A reading draws a title
  (`kicked pull requests per <step>`, or `kick rate per <step> (%)` after `t`, the step in words
  from `step_words`: `hour`, `3 hours`, `day`, `2 days`, `week`, cut with `…`; it takes a chart row
  and is left out before the last one, #158), the y ticks (the
  top a round 1, 2, 4, 6 or 8 × 10ⁿ, its half when even; in rate mode of whole percents), one
  eighth-block bar per step in `KICKED` red, its kicks or, in rate mode, its kicked ÷ queued
  (`Bar::value`; none for a bar that queued nothing)
  (a slot of `plot / bars` cells, one left blank between bars when a slot has two or more),
  the axis with an accent `▲` under the selected bar, the date labels (4 or 5 for today, the
  week and the month; each 1st of a month inside the window for the last 3 months; `Jan` `Apr` `Jul` `Oct` for a year, each
  at the start of the bar holding it), a blank line, the
  dim scope (`today · read at HH:MM:SS`, or the bar: `Jan 15 06:00–07:00`, `Mon Jan 11` for a
  day, `Jan 15–Jan 21` for a bar over several days, then its value in the mode shown, `· 2 kicked`
  or `· 67% kicked` (`<1%` for a kick that rounds to 0), `· – kicked` with none queued, from the same `totals` as the tree), and the
  totals as a tree, the `kicked` row in `KICKED` red: `queued`, then
  `├ merged`, `├ kicked`, `removed otherwise` and, when not 0, `still queued`, the last drawn
  with `└`, counts and percentages of `queued`
  (`Totals::percent`, `–` with none queued) right-aligned in their columns, the labels cut with
  `…` first when the popup is narrow. When a kicked pull request merged unchanged or a merge
  skipped the queue, a blank line, `* Insights` (U+F0EB for the `*` under nerd icons, never the
  emoji, whose width differs between terminals) and each count above 0, the flaky one first,
  wrapped under a two-space indent. Each is added on its own while it fits: one with no room to
  wrap, or that would leave the chart less than its axis, dates, title and one row, is left out, and
  the heading shows only with one of them. The chart takes what the tail leaves, its rows rounded down to even from 4 when the
  top is even, so the half tick shows. The plot width is
  worked out before the bars, since the tick labels' width depends on the tallest bar: `plot`
  widens the labels until the top of both modes (the count's and the rate's, 100 when nothing
  was queued) at the step the rest of the width allows fits them, so every row is exactly the
  width and `t` never changes the step or the selected bar's span; one pass over the kicks
  (`kicks_at`) and one over the adds (`adds_at`) bucket them per bar, by their add's time. The width is
  written to `App::health_plot`. No step fits: `too narrow for the chart`; no row
  for a bar: `too short for the chart`; the tree still drawn either way. The hint line at the bottom is dim, its `t rate` reading `t count` in rate mode; while `R` asks, its question takes the hint's place,
  not dimmed, wrapped to two lines.
- **The memory popup** (`memory.rs`) is centred over the body, at most 80 × 24, titled
  `<system> · <env>` (the application, the `[[repo.deploy]] system`; `<env>` alone when it is
  blank, #277), with the dim `h/l resource · d pods · r re-read · Esc close` at the bottom. Its first line
  names every `Resource` (`Memory  CPU`, two spaces apart), the shown one bold and reversed like
  the tab bar's active tab, the others dim, so the title no longer names the resource. Before the
  first answer: `reading <memory|CPU> from New Relic…`; a failure: its message in red, wrapped; no sample: `no
  samples in the last hour for container <deployment> in <namespace>`, wrapped. An answer draws ratatui's `Chart`, one braille line per pod:
  each running pod (a sample begun within 180 s of the read, `model::memory::split_running`) in the ANSI colours of `COLOURS`, cycled
  over running pods only, and each replaced pod in `DarkGray`, drawn first so a running line
  stays on top where they cross (#279); the y axis from 0 to the highest sample rounded up to 10 %
  (labels `0%`, half, top), with no cap, since CPU passes 100 % when a pod bursts, the x axis from the first to the last sample with three `HH:MM`
  labels; then conveyor's own legend (`━ <pod>` per running pod, then one `━ N replaced` when
  a pod was replaced, alone when none runs, packed on lines, a name wider than the popup cut
  from the left with `…`, since pods of one deployment differ at the end; ratatui's legend hides
  itself past a quarter of the chart; it takes at most the rows the chart's 5 leave, and the pods
  past them fold into a dim `+N more` that ends its last line, `N` counting pods, so a hidden
  `replaced` entry adds its `N`) and the dim `read at HH:MM:SS`. Under 24 cells:
  `too narrow for the chart`; under 5 chart rows: `too short for the chart`.
- **`d` splits the chart popup with a pod timeline** (`timeline.rs`, #280,
  `plans/phase-109-pod-timeline.md` holds the states and widths). While it is open the popup
  grows to at most 160 columns, and once an answer with samples is on screen the chart (no legend) takes the left half
  under the resource line, a blank, `│` and a blank part it from the timeline, and `read at`
  spans both. The timeline reads `Pods`, a dim axis with the chart's three labels, then one
  group per ReplicaSet (the pod name less its last `-` part, shown less `<deployment>-`), oldest
  first by earliest sample (a tie by hash), each whose earliest sample is more than 180 s
  (`RUNNING_WITHIN_SECS`) after the reading's first with `▾ HH:MM` (one there at the window's
  start, or that only missed a scrape or two, shows no time); under it one row per pod by
  name, its last `-` part indented two cells and a bar from its first sample: a running pod's
  in its chart colour to the last column, a replaced one's `DarkGray` ending in `╸` at its last
  sample. Rows past the room fold into a dim `+N more`, `N` counting pods. An inner width under
  51 (24 for each half and the separator) shows the timeline alone under the resource line.
- **Overlays show what lands under them.** The help and changelog panes replace the footer
  with a hint, so while `App::notice` is set (a merge, rerun or update result that landed while
  the pane was open) the footer shows the notice instead; the next key clears it as usual.
- **The help is a centred box of grouped keys** (#222). `KEYS` holds `(group, key, what)`, one
  key per entry, grouped `MOVE`, `VIEW`, `OPEN`, `ACT`, `OTHER`; `draw_help` draws `MOVE` and
  `VIEW` left of the other three when both columns fit the body, else one column, each column's
  keys padded to its own widest, keys bold, descriptions dim, headings in `style::ACCENT`. The
  box is as wide as its content (never the full width), centred over the body, and ends with a
  legend of the focused column's card glyphs, wrapped by item: My PRs from `glyph`, `pr_glyph`
  and `eye`, the queue and Main builds from `build_glyph`, so they follow those functions;
  Deployed's four row glyphs are written out in `help::legend` because `deployed_row` picks them
  inline, so a change to one must change the other; its health icons come from `health_icon`. `keys_for` rewrites `p`, `b` and the tab keys per column and
  `[ui.keys]`. A box taller than the body scrolls with `j`/`k` and the arrows
  (`App::help_scroll`, clamped by `draw_help` like the changelog's, which also sets
  `App::help_overflows`), and every other key closes it, so `q` and `Esc` work from any scroll
  position; a box that fits closes on any key and its footer says so. `S`'s actions are not listed: the
  popup shows them and no layout had room for them on one line.
- **`c` shows the changelog, and every release writes one.** `CHANGELOG.md` is
  `include_str!`ed, so the pane always matches the binary and needs no network. In the pane
  `j/k`/arrows move a line, `Ctrl-d`/`Ctrl-u` half a page, any other key returns (like the
  help, so `q` closes it rather than quitting). `tests/changelog.rs` runs
  `changelog::check(CHANGELOG, CARGO_PKG_VERSION)`: the top entry is the crate version (only
  in a release commit: at `0.0.0`, the constant version of `main` and every branch, the file
  is the `# Changelog` heading alone, which `tests/changelog.rs` pins), every
  heading reads `## vX.Y.Z (YYYY-MM-DD)` with a real calendar date, versions strictly descend, every entry has a `- `
  bullet with text (an indented line continues the bullet above it) and no bullet repeats an
  older one. Every `v*` git tag must keep its entry (`check_released`): in a release commit the
  bundled file holds every tag up to the crate version; at `0.0.0` the newest tag's
  `CHANGELOG.md`, read with `git show`, holds every tag and passes `check`, so relabelling or
  deleting an old entry fails too; that test needs the tags, hence `fetch-depth: 0` in CI's
  `check` job, and it fails loudly in a clone without them. The pane of a build from `main`
  shows the heading alone, not the releases.
- **Refresh feedback.** Fetchers send `Input::Fetching(stage)` before each fetch and set the
  column's `refreshing` flag; `Data` clears it. One braille spinner (frame from `app.now`, 100
  ms per frame, so the 250 ms tick advances it) is drawn at the very start of the footer while
  `App::any_refreshing()` holds and zen is off, whichever column is focused; column titles and loading bodies
  carry no spinner. The footer says
  `refreshed just now` for 3 s, then `refreshed at HH:MM:SS` local time
  (`utc_offset_secs` from `chrono::Local` in `main`, 0 in tests). The bottom right holds the
  static `ui::logo(icons)`: the dim rail `▪─▪─▪▸`, or under `nerd` the cube U+F01A8 in
  `style::ACCENT` (one cell, like every Nerd Font icon), then a dim `conveyor v` and the crate
  version; nothing there changes between ticks. Under
  `--demo` (`App::demo`) a bold magenta `demo` sits in front of it, always, and alone at the
  right of the help and changelog footers: magenta is used nowhere else, so it never reads as
  a status.
- How the details pane scrolls (`draw_details` owns the clamp), the log pane and zoom: see `src/app/AGENTS.md`.
- What the `S` popup offers and when an action asks `y`: see `src/app/AGENTS.md`.
- **The k9s splash is drawn by `open::SystemOpener`, not by `ui::draw`.** `ui::splash::Splash` is a
  widget the opener renders into a buffer and writes as its diff against an empty one (so the cell
  a wide character covers is never written), because a `Terminal` shows the cursor when it is
  dropped; it is not in `docs/details.png`, and the demo never shows it.
- The keymap behind `KEYS`: see `src/app/AGENTS.md`.

## Screenshots

- `scripts/screenshots.sh` renders `docs/details.png` (with the Nerd Font icons: it writes
  `icons = "nerd"` into its temporary config) and `docs/plain.png` (the default plain icons),
  plus one `shoot` per extra view. Freeze lays out an SVG with the font embedded; headless
  Chrome rasterises it, because freeze's own PNG output cannot draw Nerd Font glyphs.
- The script adds Menlo (DejaVu Sans Mono on Linux) as the SVG's fallback font family:
  FiraCode lacks `✗ ⊘ ▸`, and Chrome's default fallback is wider, so every row holding one
  shifted and the borders jogged.
- It runs `conveyor --demo`, which reaches neither `gh` nor `kubectl`, with `HOME` a tempdir
  (through `env`, see the e2e trap in `tests/AGENTS.md`), so the screen shows the demo's footer
  marker too. It sets `TZ=UTC` and `CONVEYOR_DEMO_NOW`, so an unchanged view renders the same
  bytes on every run (`tests/scripts/screenshots.rs`).
- `scripts/truecolor.py` keeps reversed text (SGR 7, drawn as swapped colours, since freeze
  ignores the code) and struck-through text (SGR 9, which freeze draws), so the active tab and a
  struck tab show as they do in a terminal.
- `scripts/svg-cells.py` moves freeze's background cells onto the font's advance: freeze places
  them on a grid of `font size / 1.68` while Chrome draws FiraCode at 0.615 em a cell, so a
  reversed tab drifted up to four cells left of its text by the right edge.
- `svg-cells.py` also gives each run of braille a `textLength` of its cells
  (`lengthAdjust="spacingAndGlyphs"`): FiraCode has no braille, and the fallback's advance
  pushed the rest of every chart row, and the border, to the right (`docs/memory.png`).
- The cell after a CJK character shows a gap, which keeps CJK out of the demo fixture: freeze
  puts `dx` = two of its cells minus 1 em before each wide character, and the CJK fallback font
  draws 1 em where two FiraCode cells are 1.23 em. Giving each wide character's `tspan` a
  `textLength` of two cells with `lengthAdjust="spacingAndGlyphs"` (and no `dx`) in
  `svg-cells.py` would close it by stretching the glyph; not done (#163).
