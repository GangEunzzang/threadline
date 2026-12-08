# Threadline

Threadline is a desktop app for building software with AI coding agents, one feature at a time. Each feature keeps one thread from spec to shipped code.

1. **Describe it.** Write what you want and approve the spec.
2. **Build it.** An agent you already use (Claude Code or Codex) works on its own branch and folder. You can chat with it while it works.
3. **Check it.** Run your tests on the feature branch. Failures go back to the agent in one click.
4. **Ship it.** Merge it locally or open a pull request. The spec is committed with the code.

It runs on your machine, with your own agent sign-in. Your code and specs stay local.

> Status: early. Spec → build → QA → ship works end to end. The design stage is next. See [docs/features.md](docs/features.md).

## Run it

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

New to it? Choose **Try it with a sample project** on the welcome screen, or read the [user guide](docs/guide.md).

The first time you open a repository under Desktop or Documents, macOS asks whether Threadline may access that folder.

## How it is built

- **`apps/desktop`**: the Tauri shell and the React UI.
- **`crates/tl-daemon`**: the background process. It runs agents, git and checks, and keeps runs alive when the window closes.
- **`crates/tl-core`**: the domain. Each feature's thread is an append-only event log, and screens are projections of it.
- **`crates/tl-agents`, `tl-git`, `tl-store`**: adapters behind the ports defined in `tl-core`.
- **`packages/ui`**: the design system.
- **`packages/api-client`**: typed RPC, generated from the Rust contract.

New here? Read the [user guide](docs/guide.md).

Read [docs/architecture.md](docs/architecture.md) and [docs/ux-principles.md](docs/ux-principles.md) before contributing.

## License

[AGPL-3.0](LICENSE)
