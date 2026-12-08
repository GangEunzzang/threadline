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

If you change a type that crosses the RPC boundary, regenerate the TypeScript types with `pnpm gen:api` and commit them. CI fails when they're out of date.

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
- **Words people understand.** Interface text is short and says what happened or what to do next. See [docs/ux-principles.md](docs/ux-principles.md).
- **Few comments.** Comment only what the code can't say: an invariant, or why a workaround exists.

## Commit messages

Use `type: summary` in the imperative (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`), then a short body that says what changed and why.

## Reporting bugs and asking for features

Use the issue templates. For security problems, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## License

By contributing, you agree that your contributions are licensed under the [AGPL-3.0](LICENSE).
