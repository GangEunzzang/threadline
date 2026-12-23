# Testing

Threadline has three layers of tests. The first two run on every pull request; the third is the one that tells you whether a feature works for a person.

| Layer | Where | What it proves |
|---|---|---|
| Unit tests | `cargo test`, `pnpm -r test` | A function does what it says on the inputs someone thought of |
| Journeys | `node apps/desktop/e2e/run.mjs` ([CONTRIBUTING](../CONTRIBUTING.md)) | A screen works with the stand-in agent on a tidy fixture |
| Real use | `node apps/desktop/e2e/realuse/realuse.mjs` | The whole product path works on a real repository, and its numbers are right |

## The rule

**A feature is not done until it has been run on a copy of a real repository and its numbers have been cross-checked.**

A passing typecheck, unit test or journey is not that. In December 2026 a trial on a 1,600-endpoint backend found a docs check whose errors were 90% false, an API reference that documented the signed-in user as a query parameter, a done-when list counted two ways and a setup screen that dropped edits. Every test passed, because the tests used a stand-in agent and fixtures written by the person who wrote the feature. Fixtures say what you expected; a real repository says what is there.

## The real-use harness

```sh
node apps/desktop/e2e/realuse/realuse.mjs --repo <path> [--agent fake|claude] [--task <file>] [--out <dir>]
```

It runs the path a person takes, on any local repository: add the repository, keep its record on this Mac, edit setup, collect outside work, Rules, Map, Docs, the context briefing, a feature from spec through build and checks to a commit, then quit and reopen. It takes a screenshot per step and writes `result.json` with the steps, the numbers it read and its findings.

What it does not touch:

- **The repository.** It is copied to a temp folder first (without `node_modules`, virtualenvs and build output) and the copy's push address is disabled. Nothing is pushed and no pull request is opened.
- **Your app data.** The background service gets its own data folder, socket and keychain name.
- **Your agent settings.** `--agent claude` runs the real Claude Code CLI with a copied HOME that holds only what signs it in: no settings, hooks, sessions or instruction files of yours. Hooks Threadline installs land in the copy. `--agent fake` (the default) uses the stand-in from `apps/desktop/e2e/fakes/`.
- **Your screen.** The UI runs in headless Chromium.

Options: `--checks "<command>"` sets the checks command (otherwise the one setup suggests), `--path <dirs>` adds folders the checks need to the agent's PATH, `--task <file>` is the feature request (a default one is used with the stand-in), `--sample <n>` how many endpoints to compare with the source on a large repository, `--strict` fails on minor findings too, `--keep` keeps the temp folder.

### What it asserts

The harness does not check that screens render. It works out the truth a second way, with code of its own in `realuse/truth.mjs` that shares nothing with Threadline's readers, and compares.

| Check | Compared with |
|---|---|
| The Map's endpoint count | A plain search for route declarations in the source |
| Sampled endpoints' full paths | A second resolver that follows `include_router` prefixes from the source |
| Every number shown twice | Itself: endpoint and table counts across the Map's header, cards and lists, the API and database reference and the Docs screen; the health score across the strip, the Health page and the API; done-when totals across chat, panel and Ship; cost and runs across the feature, Ship and Agents |
| Done-when items | The spec's top-level bullets, and each piece of evidence on the item it was written for |
| Every broken link the docs check reports | A second resolver for files and heading anchors (GitHub's ids and the common site generators') |
| The generated API reference | The handler signatures read again: nothing the framework injects is a parameter or in the `curl` example, every path parameter is listed, a request model is not a query parameter |
| `git status` of the repository | Empty after every step while the record is kept on this Mac; the default branch has not moved; no feature branch reached a remote |
| Agent runs | Every time the agent was started against the runs Agents lists |
| Setup | An edit is still there after closing and reopening the screen, and after quitting and reopening the app |
| The issue keys of collected threads | Commit subjects: a key that is always part of a longer name (`DOCK-9` in `DOCK-9X`) is not a key |

Each failure is a finding with a severity: `blocker`, `painful`, `minor` or `cosmetic`, as a person using the product would call it. The run exits 1 on a blocker or painful finding (`--strict`: on any).

A fixture can carry its own ground truth. `.realuse/expect.json` lists what a run must find (endpoint paths, the broken links there really are, the parameters of some endpoints, names that are never parameters) and `.realuse/history.json` the commits to replay; both are removed from the copy before Threadline sees it.

### When to run it

- **In CI, on every pull request**, with the stand-in agent on `apps/desktop/e2e/fixtures/messy`: a small backend that carries the shapes that broke on the real one (Korean, Japanese and numbered headings, nested router prefixes written over several lines, dependency-injected parameters and their type aliases, a hyphenated product name in commit titles, nested done-when bullets, no UI, a long checks command).
- **Before every release**, with `--agent claude` on a copy of a real repository you know well.
- **After any change to** setup, the Map, Docs, Rules, collecting outside work or the feature flow (spec, build, checks, commit, ship), with `--agent claude` on a real repository, before you call the change done.

When a run on a real repository finds something the fixture did not, add the shape to the fixture (and its `expect.json`) in the same change as the fix. That is how the next one is caught in CI.

### Reading a result

```sh
jq '.findings[] | {severity, title, expected, actual}' <out>/result.json
jq '.numbers' <out>/result.json
```

`numbers` holds what was read where (for example `map.endpoints`, `map.grep`, `docs.reference_endpoints`, `docs.false_positives`, `feature.cost_on_screens`). A finding whose id starts with `screen:` means a control was not found and the harness used the API instead: the step still ran, and the screen's label probably changed. A finding whose id starts with `step:` means a step could not be done at all.

Never commit anything from a run on a private repository: not the result, not the screenshots, not an example copied from them. Write a neutral shape into the fixture instead.

## The map's ground truth

`crates/tl-project/tests/corpus/*.txtar` says what a repository means, for every framework the map reads. One file is one small repository in the format Go's own tools test with (and the shape of tree-sitter's corpus: the input and what a person says it is, side by side): a description, the files after `-- path --` lines, then `-- expect --` with one line per endpoint, table, job and outside call.

```
GET /api/orders/{id} | app/orders.py | read_order | auth=current_user | res=OrderOut
table orders | Order | app/models.py | users
job cron nightly | app/tasks.py |
```

`cargo test -p tl-project --test corpus` compares both ways: a line the readers miss is **missing**, one they report that isn't there is **invented**, and either fails. `CORPUS=flask cargo test …` runs the cases with that in their name. An empty column, or a column left out, asks nothing; `auth=` with nothing after it says there is no guard.

**Write `expect` from the source and the framework's documentation, before running the readers, and never by copying what they print.** A recorded snapshot only says the output did not change; both times the map was badly wrong, a snapshot would have kept it wrong.

- **A new framework, or a shape of one we misread:** a new case, or the shape added to the framework's case, in the same change as the reader. Give it the awkward parts real code has: a router in another file under another name, a prefix kept in a constant, a call spread over lines with a comment in the middle, a route quoted in a docstring, a router nobody mounts, tests and generated files with routes of their own, Korean in every place a person writes.
- **A screen or a client call:** the same files, with `screen /orders/:id | src/pages/Order.tsx | name | area | /orders` (the last column is the parent's route) and `client GET /api/orders | src/api.ts | /orders` (the screens that reach the call, or `none`).
- **A shape found on a private repository:** rebuild it with neutral names. Nothing is copied.

**Who checks the person who wrote `expect`?** The frameworks. `corpus/oracle.py` starts the Python cases that say how (`# served by: fastapi . shop.main:app` under `-- expect --`), asks FastAPI, Starlette, Flask and Django which routes they serve, and compares. CI runs it, and it needs nothing of Threadline's:

```sh
uv run --no-project --with-requirements crates/tl-project/tests/corpus/oracle-requirements.txt python crates/tl-project/tests/corpus/oracle.py
```

**At scale**, `node apps/desktop/e2e/realuse/crosscheck.mjs` reads the generated backend (1,051 endpoints, 84 tables) and compares every endpoint's file, line and full path with a plain search and a second `include_router` resolver, and with `--app app.main:app` with the running app's own routes. It is held to 100% precision and recall. `--repo <path>` does the same for any repository on this Mac: it only reads it, and prints numbers, no paths, unless you add `--show`. When the two methods disagree, read the source before deciding which one is wrong, and fix that one.

### Where a promise of the map is tested

| Promise | Test |
|---|---|
| Every endpoint, table, job, outside call, screen and client call is found, and none invented | the corpus above, `corpus/oracle.py`, `realuse/crosscheck.mjs` |
| A count is the length of its list, everything is in one area, nothing points at something that isn't there, a search hit opens, reading again changes nothing, no text makes a reader panic | `cargo test -p tl-project --test map_invariants`, on every corpus case and committed fixture, as they are and damaged at random (`SEEDS=500` looks further after a reader changed) |
| What makes one domain, and which domain reads whose tables | `corpus/grouping.txtar`: a `domain orders \| 2 endpoints, 1 tables, 0 jobs \| reads users` line in `expect`. A case with one such line has to list every domain |
| A record kept on this Mac follows the branch checked out, both ways, and a record from before opens as it was | `map_follows_code` (`World::private`), and the Map journey **The map kept on this Mac follows the branch** |
| Shipping a feature updates the map | the Map journey **Shipping a feature updates the map**: real git, the stand-in agent, the Ship button |
| Who calls an endpoint, what a screen uses and what a backend change breaks, across two repositories | `cargo test -p tl-project --test links`, against `tests/links/two-repositories.txtar` |
| A commit changes exactly its part of the map and what a person named or placed stays; a moved file, another branch, rewritten history; drafted journeys run, and a broken screen fails its own journey at the step that broke | `cargo test -p tl-testkit --test map_follows_code`: real git, the real readers and real commands on a throwaway repository, compared after every step with a first reading of the same code |
| Missing prerequisites ask, get fixed and the run goes on | `cargo test -p tl-testkit --test get_ready`, with stand-ins for Docker, the simulator and tools |

**Prove a new test bites.** Break the product on purpose where the test looks (drop a prefix, skip a filter, return early), run the test, see it fail for that reason, and put the code back. In December 2026, 28 such breaks were tried on the map: the Rust tests that existed before missed 17 of them, and two got past the new ones until a case was added.

A new promise goes in the row it belongs to. A rule that holds for every repository is an invariant, not an example.

## What CI runs, and when

`scripts/ci-route.mjs` reads the files a change touches and turns jobs on. A path it can't place runs everything, so a new folder is safe by default. `node scripts/ci-route.mjs --files a,b` shows what a change would run; `--self-test` holds the cases and runs in CI.

| Change | Runs |
|---|---|
| Docs only (`docs/`, top-level `*.md`, issue and PR templates) | `guards`, `docs` |
| Rust (`crates/`, `Cargo.*`) | `rust` on Linux, every journey, real use, release checks |
| The Mac shell, `Cargo.lock`, `tl-keychain`, or a Rust file with `target_os` | the above, and `rust-macos` in the **macOS** workflow |
| One folder under `apps/desktop/src/features/` or `entities/`, or one journey file | `web`, that screen's journeys plus first-run, workspace and the crawler, the crawler in WebKit |
| Shared UI code, the shell, the harness, `threadline/map.json`, a workflow, anything unplaced | everything |

main runs one run at a time over everything that changed since it was last green, and adds the static Linux builds when Rust changed and the WebKit journeys when the UI did. Every night (and from **Run workflow**) everything runs.

What needs a Mac is its own workflow, **macOS** (`macos.yml`): the Mac shell's build and the Rust tests on macOS for the changes in the table, and every night those plus the journeys marked `macOnly`. It is apart because macOS runners are scarce: a job can wait fifteen minutes and be cancelled for want of one, and that should neither hold up nor fail **CI**. Cancelled macOS jobs on main are run again up to three times.

**PR checks passed** is the one check to require. It fails when any job that ran failed or was cancelled.

Journeys run in shards cut by time. `apps/desktop/e2e/timings.json` holds the seconds each screen takes; refresh it from the `e2e-results-*` artifacts of a run with `node apps/desktop/e2e/timings.mjs <results.json>…` when shards drift apart or a screen is new (a screen with no timing counts as 45 s).

There are no retries anywhere. A test that fails one time in ten is a bug in the test or in the product, and both kinds have turned up: reproduce it by running that one test in a loop, find the race, and fix it there.

## Before you open a pull request: your journeys, in WebKit too

The app's window on macOS is WebKit, and CI runs most journeys in Chromium. A journey you added or changed has to pass in both before the pull request is opened:

```sh
pnpm --filter @threadline/desktop exec playwright install webkit        # once
node apps/desktop/e2e/run.mjs <screen> --journey "<name>"
E2E_BROWSER=webkit node apps/desktop/e2e/run.mjs <screen> --journey "<name>"
```

It fails on a page error too (`page errors:` in the output), not only on a failed step. Editors, focus, selection, clipboard, drag and scrolling are where the two engines differ; the first WebKit-only failure on main was an editor that set the caret before WebKit had moved focus. CI runs the crawler in WebKit on every UI change and the Docs, Features, Spec, Settings and Connections journeys in WebKit on main, so a journey on another screen is checked in WebKit only by you.

## Journeys that don't flake

- Wait for the thing, not for time. `t.until(fn, { what })` and locator waits say what they waited for when they time out; `waitForTimeout` says nothing and is either too short on CI or too long everywhere.
- Read after the cause, not next to it. If a click starts something in the service, wait for its result (`t.until`) before reading the stand-in agent's calls, a file or the page.
- `t.idle(id)` means "the last run has ended", and right after you start a run the last run is still the one before. When a step starts a new run (a handoff, a retry, a send), wait for that run by something only it has: its agent, a higher run count, its reply.
- A click is not retried. Before clicking a point (a canvas, a design frame), wait until what is under it has stopped moving.
- A wait over 30 seconds, a fixed sleep or a skipped journey needs its reason on the line: `// why: the first build compiles the sample app`. Without one it counts against a ratchet.

### Layout guard

`node apps/desktop/e2e/run.mjs layout` runs the crawler in Korean on a generated big backend (`e2e/lib/bigrepo.mjs`: 42 domains, 1,051 endpoints, 67 docs with long Korean titles, a 104-message chat) and on the sparse Expo fixture, in four windows: 1728×1084 in the light theme, pressing every tab and filter, then 1440×900 in Solarized dark, 1280×800 in dark and 1024×768 in light, opening every page once (the two narrow ones open one generated page of each kind instead of all of them). It walks every sidebar page, the features, every page of Settings (from Settings' own list, so a new page is walked too), a domain's page, and every generated reference and wiki page, and measures every state it reaches:

| Rule | Fails on |
|---|---|
| `overlap` | two runs of text drawn on the same pixels with nothing opaque between them |
| `clipped` | text cut off by its own box with no ellipsis and no `title` to read it whole |
| `raw-path`, `raw-placeholder`, `raw-asset-path` | an absolute `/Users/…` path, a `{placeholder}` or an `…/icon.svg` path in what a person reads |
| `primaries` | more than one primary button on screen (the two touching halves of a split button are one) |
| `destructive-primary` | a filled primary button whose label disconnects, deletes, clears, resets or discards |
| `squashed` | a table cell wrapped to five or more lines in a column under 200px (or a fifth of the row) while a wider column beside it holds one or two lines |
| `uncapped` | more than 30 of the same row or card under one parent with nothing that cuts the list (`CappedList`, a **Show n more** button) |
| `particle` | an unresolved Korean particle: `이(가)`, `을(를)`, `와(과)`, `은(는)`, `(으)로` |
| `count-mismatch` | a number marked `data-count-of="name"` that differs from the rows of the list marked `data-count-list="name"` under the same parent |
| `english` | in the Korean interface, a sentence of four or more English words outside `code`, `pre`, `blockquote`, `[data-quoted]`, `[data-doc]` and anything with its own `lang`; measured on the big backend, whose own text is Korean, not on the sample app, whose names and docs are English |

**Counts and their rows.** Where a heading or a badge counts the rows under it, put `data-count-of="work"` on the element that shows the number (the number is its `data-count` attribute, or the first integer in its text) and pass `countOf="work"` to the `CappedList` under it, which marks the list with `data-count-list`, the number of rows it holds in `data-count-total` and what is still behind **Show n more** in `data-count-more`. The guard pairs the two inside their nearest common parent and fails when the number said and the number held differ.

**Quoted material.** Text Threadline did not write (an agent's stored answer, a commit message, a panic, a prompt) goes in a `blockquote` or an element with `data-quoted`; a document's own text is inside `data-doc`. The `english` and `particle` rules leave those alone, so what they flag is Threadline's own copy.

A violation is keyed by rule, the elements' tag and CSS-module class, and the route (`clipped span.branch @ feature`), never by text. The ones that were there when a rule was added are in `apps/desktop/e2e/layout-baseline.json`, by fixture and then by who owns the screen (`feature` for the feature screen, `knowledge` for Docs, Rules, Decisions, Sessions and Automations, `rest` for everything else); a key that isn't in it fails the run, and CI runs it as its own job (`layout`). Fix a violation, remove its line (`LAYOUT_BASELINE=write node apps/desktop/e2e/run.mjs layout` rewrites the lists from a run), and the `layout-baseline` ratchet keeps the file from growing. The journey **The guard catches what the audits found** draws a bad and a good page for each of the newer rules and checks the guard itself.

While working on one screen, `CRAWL_PASSES=settings,generated` runs only the passes whose name holds one of the words and only reports (`LAYOUT_BASELINE=add` adds what such a run found to the lists), and `CRAWL_LOG=1` prints every state as it is measured. `CRAWL_REPO=<a copy of a repository>` measures that repository instead of the sample app, with every rule on, and only reports.

## Ratchets

`node scripts/ratchets.mjs` counts known footguns and compares them with `scripts/ratchets.json`. A count may fall, never rise. `--list [name]` shows every place; `--update` lowers the baseline after you fixed some (it never raises one).

| Ratchet | Counts |
|---|---|
| `inline-style` | `style={{` in app code |
| `journey-fixed-sleep` | fixed sleeps in journeys and the real-use harness with no `why:` |
| `journey-raised-timeout` | waits over 30 s with no `why:` |
| `journey-hand-rolled-poll` | loops against `Date.now()` in place of `t.until` |
| `journey-unbounded-loop` | `for (;;)` and `while (true)` in journeys |
| `journey-skip-without-reason` | `macOnly`, `.skip`, `.only` with no `why:` |
| `unit-test-skip` | `.skip`, `.only`, `.todo` in unit tests |
| `rust-ignored-test` | `#[ignore]` |
| `rust-test-sleep` | `thread::sleep` in Rust integration tests |
| `request-path-unwrap` | `unwrap()` and `expect()` in `tl-daemon` and `tl-app` outside tests |
| `lint-suppression` | `@ts-ignore`, `@ts-expect-error`, `eslint-disable`, `#[allow(clippy::…)]` |
| `todo-without-issue` | `TODO`, `FIXME`, `HACK`, `XXX` without `(#123)` |
| `extra-primary-button` | primary buttons in one screen file after its first (docs/DESIGN.md → Shared UI: one primary per screen) |
| `clipped-without-ellipsis` | CSS rules that cut a line with `overflow: hidden` and `white-space: nowrap` but no ellipsis (use `Truncate`) |
| `date-format-bypass` | dates formatted outside `shared/time.ts` |
| `layout-baseline` | lines in `apps/desktop/e2e/layout-baseline.json`: layout violations the crawler tolerates (see Layout guard) |
| `duplicate-figure` | places marked `ratchet:duplicate-figure`: one figure on screen worked out in more than one place |

When you find a number shown in two places that is computed twice, and can't fix it in the same change, leave `// ratchet:duplicate-figure <what>` at the second place. It shows up in the count until someone makes it one.

## Recorded agent transcripts

`crates/tl-testkit/transcripts/<agent>/<cli version>/<scenario>/` holds what Claude Code and Codex really printed (`stream.jsonl`), handed to hooks (`hooks.jsonl`) and saved (`session.jsonl`), with a `meta.json` whose `expect` a person wrote from reading the recording. The drivers, session readers, terminal status hooks and outside-session collecting are tested against every recording (`cargo test -p tl-agents --test recorded`, `cargo test -p tl-cli recorded_hook_calls`, `cargo test -p tl-daemon every_event_threadline_hooks`).

Record again when a CLI version changes or a bug came from output no fixture has: `node scripts/record-transcript.mjs --list`, then `node scripts/record-transcript.mjs claude_code all` (or `codex all`, or `--scenario <name> --prompt "…"`). It runs your signed-in CLI once per scenario in a throwaway folder with a copied home; nothing of your own sessions is read. Read every new file, fill in `expect` by hand, then run `node scripts/scrub-transcripts.mjs --check` (CI runs it too). Old versions stay. Never copy a session from your real `~/.claude/projects` or `~/.codex/sessions`. Details: `crates/tl-testkit/transcripts/README.md`.

## Release gate

Before a release is drafted, `scripts/release-gate.mjs` runs against the built bundle: its layout and signature, its own background service and command on a private data folder, and the ten journeys in `threadline/golden-journeys.json`. `scripts/upgrade-check.mjs` opens a data folder written by the previous release with the new build and fails if any record is lost. On pull requests, `node scripts/upgrade-check.mjs --fixture` does the same from the committed copy of what v0.1.1 wrote (`scripts/release/fixtures/data-v0.1.1`), and `node scripts/release-gate.mjs --check` keeps the golden list on the map. When a change alters what is stored in the data folder, run the fixture check; if an old record can no longer be read, that is a migration bug, not a fixture to regenerate. After publishing, `release-smoke.yml` runs the gate on the published files and checks the update manifests. Details are in [releasing.md](releasing.md) → Release gate.
