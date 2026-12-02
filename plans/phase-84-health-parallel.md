# Phase 84: merge queue health reads its windows four at a time (#162)

## Context

Phase 82 (#160, v0.44.0) added this quarter, this year and last year to the merge queue health
popup (`H`). A busy queue's year is about 170 GraphQL pages of 3 to 5 s each, read one after
another, so it took 10 to 15 minutes. The owner asked (#162) for the windows to be read in
parallel, for every period, while being mindful of GitHub's rate limits. During the phase the
owner added: a year read died on one page lost to a local network drop
(`dial tcp ...: connect: network is down`) and threw the whole read away; such a page must be
read again.

Phase 83 (#164) runs beside this one; this phase takes 84.

## Verified facts (2026-12-02)

- GitHub's GraphQL docs ("Rate limits and query limits for the GraphQL API"): the primary limit
  is 5,000 points an hour per user; a query's points are its connection requests divided by 100,
  rounded, at least 1. Secondary limits: at most 100 concurrent requests (REST and GraphQL
  together), at most 2,000 points a minute on the GraphQL endpoint, at most 60 s of GraphQL CPU
  time a minute. A primary limit answers 200 with an error; a secondary one 200 or 403. Without
  a `retry-after` header: "wait for at least one minute before retrying", then exponentially
  longer, then give up after a set number of retries.
- `gh api graphql` prints none of those headers on a failure without `--include`; its stderr
  holds the message, and both limits' messages hold `rate limit`, which `Failure::said_by_gh`
  already reads as `RateLimited`.
- The search in the health query does not count against REST's 30 searches a minute:
  `gh api rate_limit` showed `search.used` 0 after a dozen health pages.
- One health page costs 1 point (`rateLimit { cost }` in the query on `github/docs`; 100 pull
  requests × `timelineItems(last: 100)` is about 101 requests, rounded to 1). A year of about
  170 pages therefore costs about 170 of the 5,000 points an hour, 3.4%.
- Timing on `github/docs` (3 to 5 s a page, as phase 82 measured): one page 3.7 and 4.3 s;
  four different windows at once 4.9 and 8.2 s; eight at once 6.3 s, and a second try of eight
  lost two calls to the local network (`dial tcp ...: network is down`).
- A network drop reaches `gh` as `Post "https://api.github.com/graphql": dial tcp ...: connect:
  network is down` (`Offline`, from `dial tcp`); a gateway error as `HTTP 502` (`Other`).

## Decided

From #162 and the owner's notes:

1. **One mechanism for every period**: `fetch_health` reads windows side by side whatever the
   period, today included.
2. **Four calls at once** (`IN_FLIGHT`). Four pages took 4.9 to 8.2 s against 3.7 to 4.3 s for
   one, so four pages cost the time of one or two; eight did a little better per page
   but doubled the burst for little gain and lost calls on a flaky network. Four calls a few
   seconds long are about 60 points a minute, far under 2,000.
3. **The rate-limit backoff belongs to the reading, not to a page** (review round 2). The first
   `RateLimited` answer drops the read to one call in flight for the rest of it and starts one
   ladder of waits, 1, 2, 4 and 5 minutes (GitHub's minimum, doubling, capped). Other pages
   answering `RateLimited` while it waits join the queue behind it without a ladder of their
   own. After the wait exactly one page goes out; if it answers, the read goes on one page at a
   time; if it is limited again, the ladder takes its next step; past the fourth wait the
   reading fails with GitHub's message. The ladder never restarts within a reading, so one
   reading waits 12 minutes at most. `gh` exposes no `retry-after` or reset time, so none is
   read. The progress line says `waiting for GitHub's rate limit… N/M` from the limit until the
   page after the wait answers, in one report per change.
4. **A page lost to the network is asked again after 2, 4 and 8 s**, the pages already read
   kept: `Offline`, `TimedOut`, `connection reset`, `connection refused` and `HTTP 5xx`. Not a
   rate limit (its own wait), not sign-in, not a GraphQL or parse error, not a panic.
5. **Splitting stays sequential per window**, as the issue says: a window's first page decides
   its split, and its later pages follow its cursor. Windows run side by side.
6. **The latest request wins, as before**: no page is handed out and no call starts once a newer
   reading is asked for, and a wait checks it every second; the calls already running finish.
7. **The slow-year known limit shrinks** to what was measured (below) and says what a year
   costs of the shared hourly budget.

Taken by the builder (smallest reversible choice):

8. **Once limited, a read stays at one call in flight to its end**; ramping back up would need
   a rule for when the limit is over, which `gh` does not say.
9. **A panic in a page call fails the reading** (`Crashed`), as a panic in the worker did, instead
   of leaving the other threads waiting.
10. **Review round 1**: the held page goes out before anything else, and nothing else goes out
    until it has been asked again; the transport errors `gh` prints for a cut connection
    (`i/o timeout`, `TLS handshake timeout`, `EOF`, `stream error`, `Client.Timeout`) are read
    again like a network drop; the page threads are named `health page`. Not done: cutting a
    network wait short when another page fails for good. Only a network retry can be waiting
    while another call runs (a held page goes out alone), so it saves at most 8 s, and the
    calls still running, which may finish, take up to 30 s anyway.
    Review round 2: the backoff moved from each page to the reading (decision 3), since four
    pages limited together each waited their own minute in turn; `EOF` alone matched `gh
    returned invalid JSON: EOF while parsing`, so only `unexpected EOF` counts as a cut
    connection; the waiting flag rides in the one progress report instead of a second one.
11. **`total` can still shrink** when a window ends with fewer pages than its count said, as it
    did before; `done` goes up by one per page and never passes `total`.

### States: what the read does

| State | Read | Popup |
| --- | --- | --- |
| a period under 1,000 pull requests | one window, its pages one after another | `reading pull requests… N/M` |
| a period over 1,000 | split windows, four at once, each paged in turn | as above, M growing as windows split |
| a page rate limited | the reading waits 1 min, then sends that page alone; one call in flight from now on | `waiting for GitHub's rate limit… N/M` |
| pages still in flight when the limit hits | answered ones count; limited ones queue behind the waiting page, no wait of their own | still `waiting…`, N grows |
| the page after the wait answers | the queue goes on, one call at a time | `reading pull requests… N/M` |
| the page after the wait is limited again | the reading's next wait: 2, then 4, then 5 min | `waiting…` |
| a limit after the reading resumed | the reading's next wait, not 1 min again | `waiting…` |
| a fifth limit in one reading | the reading fails (12 min of waits at most) | `could not read: <GitHub's message>` |
| the page after the wait lost to the network | its network retry; the wait is over | `reading…` |
| a page lost to the network, or a 5xx | asked again after 2, 4, 8 s, pages kept | `reading…` (a few seconds' pause) |
| lost three times more | the reading fails | `could not read: <message>` |
| not signed in, a GraphQL or parse error | fails at once | `could not read: <message>` |
| a newer reading asked for | no new page; a wait stops within a second; calls running finish | `News::Abandoned`, as before |

### Outside reads

| Read | Missing | Changed in between | Shared |
| --- | --- | --- | --- |
| GitHub search and timelines through `gh`, four at once | the failure line after the retries | as before (a pull request can move between windows) | 1 point a page from the 5,000 an hour the other columns use; at most four of GitHub's 100 concurrent requests |

## Design

- `sources::health::fetch_health(gh, &Search, &Pace, progress)`: `Search { repo, since, until,
  now }`, `Pace { still_latest, wait }`, `progress(Progress { done, total, waiting })`.
  Four threads in a `thread::scope` take jobs (one page of one window) from a channel; the
  calling thread hands them out, takes the answers, splits, pages, retries and reports.
- `worker::read_health` passes `thread::sleep` as the wait and sends `News::Progress(Progress)`;
  `Reading::Loading` gains `waiting`; the popup draws the waiting line.

## Tasks

1. The plan, `PLAN.md`, `plans/metrics.md`.
2. Parallel windows, the rate-limit and network retries, the waiting line.
3. Guides, known limits, the fragment; measure a year on a public repository.

## Outcome

- Built as planned, then reshaped by review: four calls at once for every period, one rate-limit
  backoff per reading (1, 2, 4, 5 minutes, one page alone after each wait, 12 minutes at most),
  network drops and cut connections read again after 2, 4 and 8 s, and one progress report per
  change carrying `waiting`.
- Red runs: `four_windows_are_read_at_once` (peak 1, wanted 4), the retry tests (one call made,
  wanted 3 to 5), the waiting line tests; round 1 the held page going out first, the transport
  errors, the thread name and the wait slices; round 2 the shared ladder (10 queries, wanted 7),
  the longer second wait (120 s, wanted 180 s), one report per change and broken JSON not read
  again. Tests green at first were broken on purpose and seen red.
- Measured once on `github/docs`, this year (3,512 pull requests, 54 calls), release build:
  91.9 s with four at once, against about 200 to 230 s one after another (54 × 3.7 to 4.3 s), so
  a busy queue's year of about 170 calls takes about 5 minutes instead of 10 to 15. The rate
  limit's remaining points moved by 47 over the read.
- Not "seconds": a window's pages follow a cursor, and four calls of several seconds bound it.
  Raising `IN_FLIGHT` or a cache on disk are the next steps if it is still too slow.
- Three review rounds, the owner's limit; the loop closed with no must left. One should is
  #177: the rate-limit state does not outlive a reading, so switching periods during a limit
  starts a new reading at four calls. Not fixed here: GitHub's own GraphQL timeout wording is
  not read again, a page in its network wait still calls `gh` after the reading failed for good,
  and a report can repeat the previous one unchanged.
- Rode along at the owner's request: the orchestrator skill's lanes table, and the rule that a
  push checks its pull request still merges (`docs/process.md`), after main's phase 83 left this
  pull request conflicted and without CI.

## Hurdles

- `api-shape` `gh` hides the `retry-after` and reset headers of a rate-limited answer, so the
  waits follow GitHub's "at least a minute, then longer" instead → code
- `review-loop` Round 1 found pages queued behind a rate-limited one going out before its retry,
  a test racing the coordinator, and transport errors that still failed the year → code
- `review-loop` Round 2 found the backoff per page: four pages limited together waited their
  minutes in turn, about 33 minutes instead of 12; it moved to the reading → code
- `review-loop` Round 3 found the rate-limit state lost when another period starts a new
  reading; the round limit closed the loop → backlog
- `process` Phase 83 merged while this pull request was open, so it conflicted and GitHub ran no
  CI on it until the owner noticed → rule in `docs/process.md`
- `test-seam` The health fake used a `RefCell` and could not be shared by four threads; it moved
  to `tests/fetch/health_fake.rs` behind a `Mutex`, with a hold that makes calls overlap so the
  number in flight can be counted → code
