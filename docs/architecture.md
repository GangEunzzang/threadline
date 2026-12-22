# Architecture

Status: **accepted** (2026-12-08) as D-4 to D-8 in [decisions.md](decisions.md).

Threadline is a Tauri 2 desktop app (Rust + React) that runs agent CLIs on git worktrees and keeps one thread per feature from spec to ship. This page fixes how the code is split so that:

1. A new stage, agent, issue tracker, check type or deploy target is a new module behind an existing interface, not an edit across the app.
2. The UI never blocks on agents, git or the network.
3. Agent runs survive closing the window.
4. Every folder maps to an area in [features.md](features.md), so a feature ID tells you where its code lives.

## 1. Processes

```
┌──────────── Threadline.app ────────────┐        ┌──────── threadline-daemon ────────┐
│ React UI (webview)                     │  RPC   │ Supervisor: agent runs, checks,   │
│   ⇅ typed client (generated)           │◀──────▶│ git, preview servers, schedules   │
│ Tauri shell: windows, tray, menus,     │ events │ Event bus · SQLite · repo files   │
│ OS notifications, updater, deep links  │        │ Ports → adapters (git, agents…)   │
└────────────────────────────────────────┘        └───────────────────────────────────┘
                                                      ▲ same RPC
                                               threadline CLI (tl-cli)
```

- **The daemon owns every long-running thing:** agent processes, test runs, preview servers, watchers. The window is a client.
  - Closing the window does not stop agents.
  - Reopening it restores everything (APP-7).
  - A crash in the UI cannot kill a run.
  - This avoids Orca's "reboot ends agents" and "frozen main process" problems.
- **One contract for every client:** JSON-RPC over a local socket (Unix socket, or a named pipe on Windows). Requests are typed, and events stream over the same connection. The desktop app, a future CLI, and future plugins all speak it.
- **The Tauri process stays thin:** windows, tray, menus, OS notifications, the updater and deep links (`threadline://feat-24`). It holds no business logic. The menu bar item follows the same rule: the window builds the menu (`app/tray.ts`) and the shell draws it and reports clicks (`src-tauri/src/tray.rs`).
- The daemon is a Tauri sidecar binary. The app starts it, and it exits after 10 minutes with no window open and no runs.

## 2. Repository layout

```
threadline/
├─ apps/
│  ├─ desktop/                 Tauri shell (src-tauri/) + React UI (src/)
│  ├─ mobile/                  Phone companion PWA, served by the daemon (MOB)
│  └─ docs/                    Docs site (OPS-8)
├─ crates/                     Rust, dependencies point downward only
│  ├─ tl-api/                  RPC contract: requests, responses, events → exports TS types
│  ├─ tl-daemon/               Process host: RPC server, supervisor, event bus, wiring
│  ├─ tl-app/                  Use cases, one module per area (see §4)
│  ├─ tl-core/                 Domain model + ports (traits). No IO, no async runtime
│  ├─ tl-store/                SQLite (events, runs) + repo files (specs, map, config)
│  ├─ tl-git/                  Worktrees, diff, commit, branch (port: Vcs)
│  ├─ tl-agents/               Port AgentDriver + drivers/{claude_code, codex, generic}
│  ├─ tl-checks/               Port CheckRunner + runners/{command, screen}
│  ├─ tl-integrations/         PrHost (the PullRequests port) router + github/, gitlab/, bitbucket/, azure/, gitea/
│  ├─ tl-deploy/               Port Deployer + command/ (runs the user's deploy script)
│  ├─ tl-bots/                 Port BotChannel + slack/ (Socket Mode), github/ (gh), linear/
│  ├─ tl-keychain/             The only caller of /usr/bin/security; a 0600 secrets.json instead in test copies
│  └─ tl-testkit/              Fakes for every port, contract test suites
├─ packages/                   TypeScript
│  ├─ api-client/              Generated types + typed RPC client + event stream
│  ├─ ui/                      Design system: tokens, components (docs/DESIGN.md)  
│  └─ config/                  tsconfig, eslint (with boundary rules), prettier
├─ threadline.yaml             Threadline builds Threadline (dogfood)
└─ docs/
```

**Dependency rule (Rust):** `tl-daemon → tl-app → tl-core ← adapters (tl-git, tl-agents, …)`.

- `tl-core` depends on nothing in this repo.
- Adapters depend only on `tl-core`.
- Only `tl-daemon` knows about every adapter, and it wires them in at startup.
- A test in `tl-testkit` reads `cargo metadata` and fails if an arrow points the wrong way.

**Dependency rule (TS):** `app → features → entities → shared`, and never sideways between features. This is enforced with `eslint-plugin-boundaries` (§5).

## 3. The domain in one picture (`tl-core`)

```
Feature ──has──▶ Thread ──is a log of──▶ Event (append-only)
   │                │
   │                └─ projected into ─▶ StageState × 5, Trace, Inbox items
   ├─ Spec (criteria, decisions, open questions)
   ├─ Variants (design)
   ├─ Runs (agent sessions) ──▶ Steps, FileChanges
   ├─ CheckResults ──linked to──▶ Criterion
   └─ Release membership
Screen (feature map) ──has──▶ Journeys ──used by──▶ checks + smoke runs
```

- **The thread is an event log.** Examples: `SpecDrafted`, `QuestionAsked`, `QuestionAnswered`, `SpecApproved`, `VariantApproved`, `RunStarted`, `StepRecorded`, `CheckFailed`, `PrOpened`, `Merged`, `Released`.
  - Every screen (stage view, trace, inbox, notifications) is a projection of this log. A new screen does not need a new table.
  - The trace view is exact by construction, because it is the log itself.
  - Events are versioned (`v` field). Old events are upcast when read, never rewritten.
- **Stages are a registry, not an enum.** Each stage is a module implementing one trait:

```rust
pub trait Stage {
    fn id(&self) -> StageId;                                // "spec", "design", …
    fn status(&self, thread: &ThreadView) -> StageStatus;   // done / active / needs_you / failed / waiting
    fn gate(&self, thread: &ThreadView) -> Gate;            // can the next stage start? why not?
}
```

  v0.1 registers the five stages. A later "Security review" stage is one new module plus a registry line, with no edits elsewhere.
- **Ports are traits in `tl-core::ports`:** `AgentDriver`, `Vcs`, `CheckRunner`, `IssueSource`, `PrHost`, `Deployer`, `Clock`, `Notifier`, `Store`.

## 4. Areas: one module per feature area, the same name everywhere

The area code in features.md is the folder name in Rust and in TS. A feature ID tells you where to look.

| Area | features.md | Rust (`tl-app/src/…`) | TS (`apps/desktop/src/features/…`) |
|---|---|---|---|
| Workspace setup | WS | `workspace/` | `workspace/` |
| Feature list | FL | `features/` | `feature-list/` |
| Spec | SP | `spec/` | `spec/` |
| Design | DS | `design/` | `design/` |
| Build | BD | `build/` | `build/` |
| QA | QA | `qa/` | `qa/` |
| Ship | SH | `ship/` | `ship/` |
| Releases | DP | `release/` | `releases/` |
| Feature map | MAP | `map/` | `feature-map/` |
| Docs | DC | `docs/` | `docs/` |
| Files | FI | `files/` | `files/` |
| Workspace screen (chat + tabs) | WK | `session/` | `workspace/` |
| Integrations | INT | `integrations/` | `integrations/` |
| Phone companion | MOB | `tl-daemon/src/companion/` (rules in `tl-core/src/companion.rs`) | `apps/mobile/` |
| App-wide | APP | `inbox/`, `notify/`, `usage/` | `inbox/`, `palette/`, `notifications/`, `settings/`, `agents/` |

### Inside one Rust area (example: `tl-app/src/qa/`)

```
qa/
├─ mod.rs          public surface: the use cases below, nothing else
├─ run_checks.rs   use case: RunChecks { feature_id } → emits CheckStarted/Passed/Failed
├─ send_back.rs    use case: SendFailureToAgent { check_id } → starts a fix run
├─ accept.rs       use case: AcceptFailure { check_id, reason }
├─ policy.rs       pure rules, e.g. "a criterion is verified when ≥1 linked check passed"
└─ tests.rs        use-case tests against tl-testkit fakes
```

- Each use case is one struct with one `execute`. It takes ports by trait, emits events, and returns a result. It never touches SQLite, files or processes directly.

### Inside one TS area (example: `features/qa/`)

```
qa/
├─ index.ts              the only import path for other code (routes + public hooks)
├─ routes.tsx            /features/:id/qa
├─ screens/QaScreen.tsx  composes components; no data fetching inside components
├─ components/           CriterionGroup, CheckRow, ScreenCheckViewer, …
├─ model/                useChecks(featureId), selectors, local UI state
├─ api.ts                queries/mutations over api-client (TanStack Query keys live here)
├─ copy.ts               every user-facing string for this area (i18n-ready)
└─ qa.test.tsx
```

Shared TS layers:

- `apps/desktop/src/app/`: the shell, router, providers, keyboard map, window chrome and sidebar.
- `apps/desktop/src/entities/`: small shared models used by several areas, such as feature, run, screen and criterion. They hold types, formatters and tiny badge components.
- `packages/ui`: design-system components only. No business words appear here.

## 5. Rules that keep it clean

1. **Areas talk through events, not imports.**
   - When QA fails, `qa` emits `CheckFailed`.
   - `inbox`, `notify` and `build` react to that event. QA does not call them.
   - In TS, features never import each other. Shared needs move down to `entities/` or `shared/`.
2. **Everything long-running is a supervised job in the daemon.** Every job has:
   - an ID,
   - a state (`queued`, `running`, `waiting_for_user`, `done`, `failed`, `cancelled`),
   - a log stream,
   - cancellation.

   The UI renders job state; it never manages processes.
3. **One contract, generated.** Rust types in `tl-api` (and `tl-core` with the `ts` feature) are the source. `ts-rs` generates the TS types into `packages/api-client/src/generated` when `pnpm gen:api` runs. CI fails if the generated files are stale.
4. **Storage is split by who owns the data:**

   | Where | What | Why |
   |---|---|---|
   | Repo, committed (`threadline/`) | specs, decisions, the feature map, `threadline.yaml` | Reviewable in PRs; shared through git; later team sync builds on it |
   | Repo, git-ignored (`.threadline/`) | worktrees, screenshots, run artifacts | Large, per machine |
   | App data (SQLite per repo) | event log, runs, inbox state, settings | Fast queries; private to this machine |
   | App data (`records/<repo>/threadline/`) | the same files as the committed `threadline/`, for a repository whose record is kept on this Mac (WS-20) | Nothing of Threadline's lands in a repository that belongs to someone else |

   Every reader and writer of `threadline/…` asks the `Records` port (`tl_core::ports`) for the file behind a path, so both places behave the same. A new file under `threadline/` goes through it too: `records.path(checkout, "threadline/rules.json")`, never `repo.join(…)`.

5. **Agents are plug-ins behind `AgentDriver`:**

```rust
pub trait AgentDriver {
    fn id(&self) -> AgentId;
    fn detect(&self) -> Detection;                         // installed? version? signed in?
    fn start(&self, req: RunRequest, sink: AgentSink) -> RunHandle; // prompt, cwd, permissions; events go to sink
    fn usage(&self) -> Option<UsageReading>;              // APP-10: plan limits of the signed-in account
}

pub trait RunHandle {
    fn cancel(&self);
    fn send(&self, text: &str) -> PortResult<()>;         // a message mid-run; Err = not supported, queue it
}
```

   - Claude Code and Codex get native drivers, which parse their structured output.
   - Codex runs `codex exec --json` (`exec resume <thread id>` for later turns). `thread.started` gives the session; `command_execution`, `file_change`, `todo_list`, `mcp_tool_call` and `web_search` items map to the same `Tool` events as Claude Code (`Bash`, `Edit`/`Write`/`Delete`, `TodoWrite`, …); `turn.completed` gives `Usage` (Codex reports the thread's total, so the driver subtracts what the thread had used before) and the end. Plan limits come from the thread's session log (its last `rate_limits` record) at the end of each run and go out as `Limits`, which update the usage book; a failed turn that says a limit ran out sets `hit`. Permissions map to sandbox modes: read-only for spec runs, workspace-write otherwise, with network access only when commands are allowed or `codex:network` was allowed from a refused command (the same `Refused` event and card as Claude Code).
   - A session is resumed only by the agent that started it. When another agent takes a thread over, its first prompt starts with a summary built from the thread's events (`tl_core::handoff`): what was asked, files changed, the last reply, open done-when items and failing checks.
   - Messages sent during a run (BD-6): Claude Code runs with `--input-format stream-json --replay-user-messages`, so `send` writes into the live session; the run ends at the first result after every message was echoed back, and stdin closes. Codex (`codex exec`) takes no input mid-run, so its `send` fails and the app records `MessageQueued`; queued messages go out together as the next turn when the run ends on its own; after **Stop** they stay queued until sent by hand (`Detection.live_input` tells the UI which).
   - A `generic` driver is configured in YAML (`crates/tl-agents/presets.yaml` for the ones that ship, `agents.yaml` in the app data for the person's own): command, args with `{prompt}`, prompt by argument, stdin or typed, output as JSON lines or text, and the arguments added for auto-approve, read-only runs, resume and model, plus `images: false` for a CLI that can't read image files named in a prompt. Its JSON reader goes by shape (session id, assistant text, tool calls, result or error), so one reader covers Gemini CLI, OpenCode, Amp, Qwen Code, Cursor Agent, Goose and Copilot CLI. Adding the 3rd to 30th agent is then a config entry.
   - Every driver must pass one contract test suite in `tl-testkit`.
6. **The same pattern holds for checks, issue trackers and deploy targets:** one trait, one contract suite, one folder per implementation.
   - Cloud workspaces (CLD) sit behind `WorkspaceProvider`: create, state, start, stop, destroy, `exec` a script with input, and `remote` (how to start a program there with its input and output streamed through this Mac). `tl-cloud` has Docker, Codespaces and a command-template provider for Fly.io, Daytona and E2B. Remote hosts added for the SSH daemon are listed here too (`SshHost`: a folder in the host's home, commands over `ssh`); the provider list is asked each time, so a host added later shows up at once. Before each run the app copies the feature folder up as a git bundle of a snapshot commit; after it, `git diff --binary` from the machine is applied to the feature folder. Agent drivers only see `RunRequest.remote`, which wraps their command.
   - Computer use (QA-11) is the daemon binary started as `threadline-daemon computer …` (put on agents' PATH as `threadline-computer`). It asks the daemon over the socket whether the feature may drive the app (`computer.gate`, which puts a card in the chat), acts through `tl-computer` (JavaScript for Automation and `screencapture`), and records each step (`computer.record`) as a thread event and map-run evidence.
7. **Plugins run out of process and speak the same RPC.** No in-process dynamic libraries. A plugin crash never takes down a run. The daemon starts each plugin with a token; its `plugin.hello` scopes the connection to the methods the manifest's permissions open and stops the app's events from reaching it. Panels are declarative JSON drawn by the app's own components ([plugins.md](plugins.md)).

## 6. Frontend stack

- React 19 + TypeScript (strict) + Vite.
- **Data from the daemon:** TanStack Query. A daemon event invalidates or patches the matching query keys, so no screen polls.
- **UI-only state** (panels, selection, composer drafts): Zustand stores, kept per area.
- **Router:** TanStack Router (typed params).
- **Large data:** long lists and logs are virtualized with TanStack Virtual. The terminal is xterm.js. The code view is CodeMirror 6, which is lighter than Monaco.
- **Terminals:** panes are PTYs the daemon owns (portable-pty), so they outlive the window. Output reaches the app as `term_data` events with a byte offset, so a pane that opens late loads what it missed; typing and resizes go back as `term.write` and `term.resize`, which the daemon handles in the order they arrive. Tabs and splits are saved per feature in the repository database; each pane's output (up to 512 KB) is written to `terminals/` in the app data every 20 seconds and when the daemon stops, and comes back as plain text after a restart.
- **Styling:** CSS variables from `packages/ui/tokens` (light and dark), plus CSS modules. No inline style values outside the tokens.

## 7. Testing

| Layer | How | Speed |
|---|---|---|
| `tl-core` rules, projections | Plain unit tests | ms |
| `tl-app` use cases | Fakes from `tl-testkit` | ms |
| Adapters (git, drivers, GitHub) | Contract suites against real tools in CI | seconds |
| UI areas | Vitest + Testing Library | seconds |
| App journeys | Playwright through `tauri-driver`, driven by Threadline's own feature map | minutes |

## 8. What this makes cheap later

| Later need | Where it goes |
|---|---|
| New agent | Config entry for `generic`, or a new driver folder |
| New stage | New `Stage` module + registry line + TS area |
| Another git host | New folder under `tl-integrations`, passing its contract suite (`contract.rs`) on recorded answers |
| CLI (`threadline checks run FEAT-24`) | `tl-cli` crate on the same RPC (built: CLI-1 to CLI-4) |
| Team sync (paid) | Sync the event log and the `threadline/` files; the private repo adds a sync adapter |
| Mobile or web viewer | Another RPC client: the phone companion (MOB) is an HTTPS front of the daemon (`tl-daemon/src/companion/`) that passes an allow-listed set of requests (`Request::for_phone`) to the same handler |

## 9. Decisions

- **D-4:** Monorepo with the layout in §2. Rust dependencies point inward, and TS dependencies follow `app → features → entities → shared`.
- **D-5:** A separate daemon owns all long-running work. The app is a client over JSON-RPC.
- **D-6:** Each feature's thread is an append-only event log. Screens are projections of it.
- **D-7:** Storage is split: committed `threadline/`, git-ignored `.threadline/`, and per-repo SQLite in app data.
- **D-8:** Agents, checks, trackers and deploy targets are traits with contract test suites. A `generic` agent driver is configured in YAML.
