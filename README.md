# Threadline

Threadline is a desktop app for building software with AI coding agents, one feature at a time. Each feature keeps one thread from spec to shipped code.

1. **Describe it.** Write what you want, or start from an issue. The agent asks about gaps, then you approve the spec.
2. **Design it.** The agent drafts three options with your design system. Pick one, or skip.
3. **Build it.** An agent you already use (Claude Code or Codex) works on its own branch and folder. Chat with it, preview the app, comment on the diff.
4. **Check it.** Run your tests, or have the agent check each done-when item. Failures go back to the agent in one click.
5. **Ship it.** Merge it locally or open a pull request with the text drafted for you. CI failures and review comments go back to the agent.

It runs on your machine, with your own agent sign-in. Your code and specs stay local. The interface is in English and Korean.

> Status: early (0.1). Spec, design, build, checks and ship work end to end, with issues from GitHub, Linear or Jira, a feature map, and a design system you can fork. See [docs/features.md](docs/features.md).

## Install

```sh
brew install --cask gangeunzzang/tap/threadline
```

Use `gangeunzzang/tap/threadline@beta` for prereleases, or download the DMG for Apple silicon or Intel from [Releases](https://github.com/GangEunzzang/threadline/releases). macOS 12 or later. Builds are not notarized yet, so the first time you open it macOS blocks it; allow it in **System Settings → Privacy & Security**. After that, Threadline updates itself.

## Run it from source

Requirements: Rust (stable), Node 24, pnpm, git, and at least one agent CLI (`claude` or `codex`) signed in.

```sh
pnpm install
pnpm dev
```

`pnpm dev` builds the background daemon and opens the app.

To install it as a normal Mac app in `~/Applications`:

```sh
pnpm app:install
```

New to it? Choose **Try it with a sample project** on the welcome screen, follow [your first feature in 10 minutes](docs/first-feature.md), or read the [user guide](docs/guide.md).

The first time you open a repository under Desktop or Documents, macOS asks whether Threadline may access that folder. `pnpm app:install` signs the app with a certificate made on your Mac (see [Run from source](CONTRIBUTING.md#run-from-source)), so macOS remembers your answer across rebuilds and updates from source.

## How it is built

- **`apps/desktop`**: the Tauri shell and the React UI.
- **`apps/docs`**: the docs site, built from `docs/` with `pnpm --filter @threadline/docs build`.
- **`crates/tl-daemon`**: the background process. It runs agents, git and checks, and keeps runs alive when the window closes.
- **`crates/tl-core`**: the domain. Each feature's thread is an append-only event log, and screens are projections of it.
- **`crates/tl-agents`, `tl-git`, `tl-store`**: adapters behind the ports defined in `tl-core`.
- **`packages/ui`**: the design system.
- **`packages/api-client`**: typed RPC, generated from the Rust contract.

New here? Read the [user guide](docs/guide.md).

Read [docs/architecture.md](docs/architecture.md) and [docs/ux-principles.md](docs/ux-principles.md) before contributing.

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) to get set up, [SECURITY.md](SECURITY.md) to report a security problem, and [docs/releasing.md](docs/releasing.md) for how releases are made.

## License

[AGPL-3.0](LICENSE)
