<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" width="96" height="96" alt="Threadline icon">
</p>

<h1 align="center">Threadline</h1>

<p align="center">
  <strong>Build software with AI coding agents, one feature at a time.</strong><br>
  Spec, design, build, check and ship on one thread, with a map of your app that keeps itself up to date.
</p>

<p align="center">
  <a href="https://github.com/GangEunzzang/threadline/releases/latest"><img src="https://img.shields.io/github/v/release/GangEunzzang/threadline?label=release&color=5E6AD2" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/macOS-12%2B-111?logo=apple" alt="macOS 12 or later">
  <img src="https://img.shields.io/badge/agents-Claude%20Code%20%C2%B7%20Codex-111" alt="Works with Claude Code and Codex">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/GangEunzzang/threadline?color=111" alt="License"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="docs/first-feature.md">First feature in 10 minutes</a> ·
  <a href="docs/guide.md">User guide</a> ·
  <a href="docs/features.md">All features</a>
</p>

<p align="center">
  <img src="docs/assets/readme/hero.gif" width="900" alt="A feature going from spec to build to checks, and the feature map updating with before and after screens">
</p>

## Why

Coding agents write code fast. Keeping track of *what* they built, *why*, and *what it broke* is the slow part. A chat log scrolls away, the spec lives in another tab, and nobody remembers which screens a change touched.

Threadline gives every feature one thread, from the first sentence to the merged pull request. It also keeps a living map of your app's screens, so you can see what each change did to them.

## How it works

**1. Describe it.** Write one line, paste a screenshot, or start from a GitHub, Linear or Jira issue. The agent drafts a spec (problem, done-when, out of scope) and asks about gaps as click-to-answer questions. You approve it.

<img src="docs/assets/readme/spec.png" alt="A spec with done-when items, decisions and the screens it affects">

**2. Design it (optional).** The agent draws three options with your design system, side by side, with which done-when items each one covers. Pick one, comment on it, or skip.

**3. Build it.** The agent you already use, Claude Code or Codex, works on its own branch in its own folder. Chat with it, watch its plan, preview the running app, and comment on the diff line by line.

<img src="docs/assets/readme/build.png" alt="The agent chat on the left and the code changes on the right">

**4. Check it.** Run your tests, and let the agent walk the app's screens and check each done-when item. A failure goes back to the agent in one click.

**5. Ship it.** Merge locally or open a pull request with the text drafted for you. Failing CI and review comments go back to the agent.

<img src="docs/assets/readme/ship.png" alt="Checks passing and the pull request ready to merge">

## A map of your app that keeps itself current

Threadline drafts a map of your app's screens from its routes and tests. Every screen gets journeys: how to get there, the steps, and what passing looks like. After each build the map runs again on its own, so you get a screenshot of every screen the change touched, before and after, side by side. Web apps run in a headless browser, iOS apps in the Simulator, and Android apps in a headless emulator.

- **Backends get a map too.** Endpoints grouped by domain, with the handler, the tables each one touches and the rules that apply.
- **No tests yet?** *Take photos* opens each page of a web app and puts its real picture on the map, signing in with a test account when the app asks. *(On `main`, in the next release.)*

<img src="docs/assets/readme/map.png" alt="The feature map: screen cards by area with screenshots and health">

<img src="docs/assets/readme/compare.png" alt="Before and after of the Cart screen, with the changed area boxed">

## Stay on top of many agents

<img src="docs/assets/readme/brief.png" alt="The Brief page: what needs you, with one action per row, and what changed">

- **Brief.** One page with what needs you (questions first, then ready to ship, then approvals), what is blocked, and what changed since you last looked. Optional daily summary to macOS, Slack or Discord.
- **Review packs.** Each finished feature on one page: what was asked, the diff by area, the screens it changed, checks and the recording. <kbd>J</kbd>/<kbd>K</kbd> to move, <kbd>A</kbd> to approve, <kbd>R</kbd> to send back.
- **Pings.** A macOS notification, Slack or Discord message when a feature starts waiting on you, with quiet hours.
- **Cost and time** for every agent run.

<img src="docs/assets/readme/review.png" alt="A review pack with the diff, changed screens and checks">

## Docs, issues and rules in the same place

- **Docs that keep up.** An API and database reference read from your code, a wiki, a health score, and suggested edits when a change makes a page out of date. Ask a question and get an answer with its sources.
- **Notion and Confluence.** Read, edit and publish pages from Threadline, and see when either side changed.
- **Linear.** Your team's issues as a list or a board, tied to the feature that works on them. GitHub and Jira issues can start a feature too.
- **Rules and decisions.** What `CLAUDE.md`, `AGENTS.md` and your skills tell agents, where they disagree, and the decisions made along the way.

## And more

- **Any agent can drive it.** `threadline mcp` lets Claude Code, Codex, Cursor or any MCP client start features, approve specs and run the map. See [driving Threadline from an agent](docs/agents.md).
- **Remote machines.** Open repositories on SSH hosts (macOS or Linux) and run agents there.
- **Multi-repo features.** One feature across web and API repositories, with linked pull requests merged together.
- **Design system.** Learned from your code, or started from Material, Carbon, Primer, Fluent or Ant, with a token editor and contrast checks.
- **Real terminals, rewind, voice.** Terminal tabs next to the chat, rewind a conversation and its files, and dictate with <kbd>⌥</kbd><kbd>Space</kbd>.

## Local first

Threadline runs on your Mac with your own agent sign-in. Your code, specs and maps stay on your machine. There is no Threadline account and no analytics. Services such as Notion or Linear are contacted only after you connect them. The interface is in English and Korean.

## Install

```sh
brew install --cask gangeunzzang/tap/threadline
```

Or download the DMG for Apple silicon or Intel from [Releases](https://github.com/GangEunzzang/threadline/releases/latest). Use `gangeunzzang/tap/threadline@beta` for prereleases. Builds are signed and notarized by Apple, and the app updates itself.

You need macOS 12 or later, git, and at least one agent CLI signed in: [Claude Code](https://docs.anthropic.com/en/docs/claude-code) (`claude`) or [Codex](https://github.com/openai/codex) (`codex`).

New to it? Choose **Try it with a sample project** on the welcome screen, or follow [your first feature in 10 minutes](docs/first-feature.md).

> Status: early (0.1). Everything above works end to end. See [docs/features.md](docs/features.md) for the full list and what is still missing.

## Run it from source

Requirements: Rust (stable), Node 24, pnpm, git, and `claude` or `codex` signed in.

```sh
pnpm install
pnpm dev          # builds the background daemon and opens the app
pnpm app:install  # installs it as a normal Mac app in ~/Applications
```

`pnpm app:install` signs the app with a certificate made on your Mac (see [Run from source](CONTRIBUTING.md#run-from-source)), so macOS remembers folder permissions across rebuilds.

## How it is built

- **`apps/desktop`**: the Tauri shell and the React UI.
- **`crates/tl-daemon`**: the background process. It runs agents, git and checks, and keeps runs alive when the window closes.
- **`crates/tl-core`**: the domain. Each feature's thread is an append-only event log, and screens are projections of it.
- **`crates/tl-agents`, `tl-git`, `tl-store`**: adapters behind the ports defined in `tl-core`.
- **`packages/ui`**: the design system.
- **`packages/api-client`**: typed RPC, generated from the Rust contract.
- **`apps/docs`**: the docs site, built from `docs/`.

Read [docs/architecture.md](docs/architecture.md) and [docs/DESIGN.md](docs/DESIGN.md) before contributing.

## Contributing

If Threadline helps you, [a star](https://github.com/GangEunzzang/threadline) helps other developers find it. In the app it is one click: the gear at the bottom of the sidebar → **Star on GitHub**.

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) to get set up, [SECURITY.md](SECURITY.md) to report a security problem, and [docs/releasing.md](docs/releasing.md) for how releases are made.

## License

[AGPL-3.0](LICENSE)
