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
