# Contributing to Threadline

Thanks for helping. This page covers how to set up, what a good change looks like, and how it gets merged.

## Set up

You need Rust (stable), Node 24, pnpm and git. An agent CLI (`claude` or `codex`) is only needed to try agent runs by hand.

```sh
pnpm install
pnpm dev
```

Before you open a pull request, run what CI runs:

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm -r typecheck && pnpm -r lint && pnpm -r test
```

CI runs only what your change touches (docs-only changes skip Rust, web and the journeys; a change inside one feature folder runs that screen's journeys), and one check, **PR checks passed**, sums it up. It also runs `node scripts/ratchets.mjs`: counts of known footguns (fixed sleeps in journeys, skipped tests, lint suppressions, inline styles, TODOs without an issue) that may only go down. How the routing, the ratchets, the recorded agent transcripts, the real-use harness and the release gate work is in [docs/testing.md](docs/testing.md).

The pull request template asks for proof before and after, the test that fails without your change, and the risk with how to back out. Fill those in: a passing typecheck is not proof.

If you change a type that crosses the RPC boundary, regenerate the TypeScript types with `pnpm gen:api` and commit them. CI fails when they're out of date.

### Run from source

`pnpm app:install` builds `Threadline.app` into `~/Applications`, and **Update** in an app built this way rebuilds it the same way. Both sign the app and every program inside it (`threadline-daemon`, `threadline`, `threadline-voice`) with `scripts/local-signing.sh`, using a self-signed identity called "Threadline Local Signing":

- The first build creates it in its own keychain, `~/Library/Keychains/threadline-signing.keychain-db`, with a random password kept in `~/Library/Application Support/dev.threadline.local-signing/` (readable only by you). Nothing asks for a password or shows a dialog, and your login keychain and trust settings are left alone.
- macOS keys privacy permissions (Desktop, Documents, microphone) to an app's signature. An unsigned build gets a new one each time, so macOS asks again after every rebuild; with one identity it stays the same. Allow access once after your first build with this script, and rebuilds keep it.
- The release workflow signs with an Apple Developer ID instead and doesn't use this script.

`scripts/local-signing.sh identity` prints the identity's SHA-1. To start over, `security delete-keychain ~/Library/Keychains/threadline-signing.keychain-db`; the next build makes a new identity, and macOS asks once more.

### Journeys: Threadline checking itself

Threadline's own screens are on its map, [`threadline/map.json`](threadline/map.json), in the same format the app writes for your repositories. Each journey's command runs the harness in `apps/desktop/e2e/`:

```sh
pnpm --filter @threadline/desktop exec playwright install --only-shell chromium   # once
node apps/desktop/e2e/run.mjs --list            # screens and how many journeys each has
node apps/desktop/e2e/run.mjs workspace         # one screen; or `all`, or --journey "<name>"
```

Each journey gets its own background service (a fresh data folder and home folder under the temp folder), the UI from vite in headless Chromium, and a fresh git repository made from `apps/desktop/e2e/fixtures/`. The `claude`, `codex` and `gh` on its PATH are the stand-ins in `apps/desktop/e2e/fakes/`: a journey scripts their answers (questions, plans, file edits, refused commands, plan limits, usage) with `t.scenario([...])`, so no journey reaches a real account. Every step writes a screenshot and `manifest.json` to `THREADLINE_RUN_DIR`, so opening this repository in Threadline and pressing **Run** on the Map shows each step. Without it, evidence goes to the temp folder; the path is printed at the end.

The **Click everything** journeys (`run.mjs crawl`) open every sidebar page and press every tree item, tab, segment and filter option they find, on the sample shop, on Northwind and on a sparse Expo app shaped like a real repository (15 screens with long names, five README-style docs under no screen, no designs). After each click they fail on a pane with no text, image or message, a console or page error, a spinner still there after 10 seconds, or a highlight that isn't on what was clicked. `CRAWL_SHOTS=all` keeps a screenshot of every state, `CRAWL_REPO=<a copy of a repository>` crawls that repository instead of the Expo fixture, and `E2E_BROWSER=webkit` runs any journey in WebKit, the engine of the macOS window (`pnpm --filter @threadline/desktop exec playwright install webkit` once). CI runs the crawler in WebKit on every UI change, and the Docs, Features, Spec, Settings and Connections journeys in WebKit on main and every night.

Journeys use tidy fixtures and a stand-in agent, so they can pass while the feature is wrong on a real repository. The **real-use harness** (`node apps/desktop/e2e/realuse/realuse.mjs --repo <path>`) runs the whole path on a copy of any repository and cross-checks the numbers on screen against the source; [docs/testing.md](docs/testing.md) says when to run it. A feature is not done until it has run on a copy of a real repository.

Run a journey you add or change in WebKit as well as Chromium before opening the pull request (`E2E_BROWSER=webkit node apps/desktop/e2e/run.mjs <screen> --journey "<name>"`): the app's window is WebKit.

A new screen or flow gets a journey: add it to `threadline/map.json` (how to get there, steps, when it passes, what to watch out for) and its code to `apps/desktop/e2e/journeys/<screen id>.mjs`. `run.mjs --check` fails when the two disagree. CI runs the journeys a pull request can reach (all of them unless the change stays inside one feature folder) and keeps the screenshots of failed runs. There are no retries: a journey that fails now and then has a race, in the journey or in the product, and gets fixed at the race (docs/testing.md → Journeys that don't flake).

## Where things go

Read [docs/architecture.md](docs/architecture.md) first. In short:

- **`crates/tl-core`** is the domain. A feature is an append-only event log, and everything you see is a projection of it. No I/O here.
- **Ports** (traits in `tl-core/src/ports.rs`) describe what the app needs from the outside world. **Adapters** (`tl-git`, `tl-store`, `tl-agents`, `tl-checks`, `tl-project`) implement them.
- **`crates/tl-app`** holds the use cases, one folder per area. They only talk to ports.
- **`apps/desktop/src`** is layered `app → features → entities → shared`. ESLint enforces the direction.
- Styles use CSS modules and the `--tl-*` tokens in `packages/ui/src/tokens.css`. Inline `style={{…}}` isn't allowed. Set a CSS variable from a ref when a value is dynamic.

## What a good change looks like

- **One purpose per pull request.** Keep the domain, use case, API and UI for one feature together, rather than one layer at a time.
- **Tests at the right level.** Domain rules in `tl-core`, flows in `tl-testkit/tests/session_flow.rs`, adapters with their own unit tests, and UI logic with vitest.
- **Tried in the app.** If it changes something you can see, say what you checked in the running app. Screenshots help.
- **Words people understand.** Interface text is short and says what happened or what to do next. See [docs/DESIGN.md](docs/DESIGN.md).
- **Few comments.** Comment only what the code can't say: an invariant, or why a workaround exists.

## Language

Threadline is open source for people everywhere, so everything in the repository and on GitHub is written in English: code, comments, docs, commit messages, branch names, issues, pull request titles and descriptions, and review comments. Korean appears only as interface copy in the Korean locale files.

## Commit messages

Use `type: summary` in the imperative (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`), then a short body that says what changed and why.

## Pull requests

Title in the same `type: summary` form, in English. Fill in the template: what changes, how it was checked (commands run and what you saw in the app), and what was not verified. Link the issue with `Closes #n`.

## Reporting bugs and asking for features

Use the issue templates. For security problems, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## License

By contributing, you agree that your contributions are licensed under the [AGPL-3.0](LICENSE).
