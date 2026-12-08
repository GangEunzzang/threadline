# Decisions

Short records of choices that shape Threadline. Newest first. Each one says what we chose, why, and what we gave up.

## D-4 to D-8 · Architecture — 2026-12-08

Accepted as described in [architecture.md](architecture.md) §9:

- D-4: a monorepo with dependencies pointing inward. A test enforces this for the Rust crates, and ESLint boundaries enforce it for the TypeScript layers.
- D-5: a separate daemon owns all long-running work.
- D-6: each feature's thread is an append-only event log.
- D-7: storage is split three ways: committed `threadline/`, git-ignored `.threadline/`, and per-repo SQLite in app data.
- D-8: ports come with contract tests. There will also be a `generic` agent driver configured in YAML.

## D-3 · Desktop shell: Tauri 2 (Rust backend, React UI) — 2026-12-08

- **Chose:** Tauri 2. The UI stays React, so the mockups carry over as they are. The backend is Rust: running agent CLIs, git, files, streaming logs.
- **Why:** a ~10 MB download instead of ~100 MB with Electron, and much less memory at idle. For an open-source app people judge on first download, that matters. The current Electron prototype is small, so switching now costs little.
- **Gave up:** the backend is in Rust, not a language the team already uses. The UI renders in each OS's own webview (WebKit on macOS and Linux, WebView2 on Windows), so screens must be checked on each OS.
- **Not chosen:** fully native Rust UI (like Zed's GPUI). Fastest, but every component would be built by hand. Too much for v0.1.
- **Note:** this does not make agents faster. Agent runs, tests and git take the same time either way.

## D-2 · Product copy in English — 2026-12-08

- Open source, for users worldwide. Docs, UI and commit messages are in English.

## D-1 · Open core, local-first — 2026-12-08

- **Core:** AGPL-3.0, free for one person, runs on the user's machine with their own agent CLIs and keys.
- **Paid, later:** team sync, shared workspaces, SSO, a hosted version — kept in separate private code.
