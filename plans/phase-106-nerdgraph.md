# Phase 106: the memory chart reads New Relic through NerdGraph

## Context

The memory chart of phase 105 (v0.58.0) failed on every real environment. The orchestrator ran
the command it builds against the real CLI: `newrelic nrql query --accountId <id> --query
"<NRQL with FACET … TIMESERIES>"` exits nonzero with `level=fatal msg="json: cannot unmarshal
array into Go struct field NRDBResultContainer.data.Actor.Account.NRQL.otherResult of type
nrdb.NRDBResult"`: the CLI's Go struct cannot hold a `FACET … TIMESERIES` answer. The tests
passed because the shim printed the rows directly. The owner approved the feature with
`gaswtr`; this phase makes it work against the real CLI.

## Verified facts (2026-12-17, at `ed5d8ea`)

- The orchestrator ran the raw GraphQL command against the real CLI, and it answers:

  ```bash
  newrelic nerdgraph query 'query($id: Int!, $q: Nrql!) { actor { account(id: $id) { nrql(query: $q) { results } } } }' --variables '{"id":<account_id>,"q":"<NRQL>"}'
  ```

  Its output is pretty-printed JSON, the rows phase 105 parses under `actor.account.nrql.results`:

  ```json
  {"actor":{"account":{"nrql":{"results":[{"beginTimeSeconds":1797468230,"endTimeSeconds":1797468290,"facet":"<pod>","max.memoryWorkingSetUtilization":49.01,"podName":"<pod>"}]}}}}
  ```

- `newrelic nerdgraph query --help` (CLI 0.106.22): one positional argument, the GraphQL query;
  `--variables`, a JSON string. Passing the NRQL and the account as variables puts no NRQL text
  into the GraphQL string, so nothing needs GraphQL escaping.
- NerdGraph answers a request it refuses (a bad NRQL, an account the key cannot read) with
  `{"errors":[{"message":"…"}]}`, and `data` or `actor` may be `null`. Whether the CLI turns that
  into a `level=fatal` exit or prints it with exit 0 was not run here; both are handled.

## Decided

1. The trait stays `Newrelic::nrql(account_id, query)` and returns the CLI's stdout; only
   `CliNewrelic` changes its argv to `nerdgraph query <GraphQL> --variables <JSON>`, the JSON
   built with `serde_json` (`{"id": <account_id>, "q": <NRQL>}`). The NRQL and its value escaping
   are phase 105's, unchanged.
2. `model::memory::parse` reads NerdGraph's answer: the rows under `actor.account.nrql.results`,
   the path in one `pointer`, the smallest place since the parser already owns the shape. The
   demo answers in the same shape.
3. An answer with a non-empty `errors` list shows its first `message` in the popup as it is,
   red like a CLI failure, whether `data` came with it or not; one without a message, or
   without the results path, reads `could not read New Relic's answer: …`.
4. A nonzero exit keeps phase 105's reading of stderr (`FATA[`, the piped `level=fatal msg=`
   unquoted, else the last line, else the exit code).

## States (what the popup shows for each answer)

| Answer | Popup body |
| --- | --- |
| exit 0, `actor.account.nrql.results` a list | the chart, or the no-samples line when it holds no sample |
| exit 0, `errors: [{"message": "m"}, …]` | red `m` |
| exit 0, `errors` with no `message` string | red `could not read New Relic's answer: expected actor.account.nrql.results` |
| exit 0, no `errors`, no results list (`actor` null) | red `could not read New Relic's answer: expected actor.account.nrql.results` |
| exit 0, not JSON | red `could not read New Relic's answer: <serde's reason>` |
| nonzero exit | red, the fatal line of stderr as in phase 105 |

## Reads from outside conveyor

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| `newrelic` on `PATH` | `newrelic not found on PATH` in the popup | found again on the next read | the user's own binary |
| the CLI's profile (API key, region) | the CLI's error, in red | the next read (30 s or `r`) uses the new profile | shared with every `newrelic` the user runs |
| the account in `[newrelic] account_id` | NerdGraph's first error message, in red | the config is read at start only | read only |
| `K8sContainerSample` for the cluster, namespace and container | `no samples in the last hour for container … in …` | each read is a fresh hour | read only |

The run carries the user's own `newrelic` settings: it inherits the environment
(`NEW_RELIC_API_KEY`, `NEW_RELIC_REGION`) and the default profile, and passes no `--profile`.
It changes nothing outside conveyor: `nerdgraph query` with a `query` operation only reads.

## Widths

No drawing changes: the popup draws the same states as phase 105, and a NerdGraph message
wraps like a CLI message.

## Outcome

- The memory chart reads through `newrelic nerdgraph query` with the account and NRQL as
  `--variables`, since `newrelic nrql query` fails on every FACET TIMESERIES answer; the parser
  reads `actor.account.nrql.results` and shows a NerdGraph `errors[0].message` as the failure.
- `docs/process.md` gains the real-program check before ready, a showstopper being fixed before
  merge.
- The orchestrator ran the build once against the real CLI (read-only, a Deployed row, `S` `g`):
  the chart drew its pods. Review round 1 was clean.
- Skipped: nothing.

## Hurdles

- `api-shape` phase 105 shipped a chart whose every real read failed: the `newrelic nrql query` CLI cannot hold a FACET TIMESERIES answer, and only a shim had run → rule in `docs/process.md`
