# Benchmark: Orca

Orca (`stablyai/orca`, MIT, Electron, v1.4.296 on 2026-12-08) runs many agent CLIs on git worktrees. It is the closest open-source app to Threadline. This page lists what to take from it, and where Threadline should be different. Ideas only; no code is copied.

Feature IDs point to [features.md](features.md).

## Where Threadline wins

1. **One thread from spec to ship.** Orca links issues and PRs to a workspace and lets agents post free-form checkpoint notes. Nothing follows one feature through spec, design, build, QA and ship. That is Threadline's whole point.
2. **Small and reliable.** Orca has 34+ agents, bots, plugins, cloud VMs, mobile apps and 500+ open issues. Its most-discussed issues are freezes, broken updates and chats stuck on "Working…". Threadline ships a small core that does one job well.
3. **Light.** Tauri instead of Electron (see D-3). Orca's docs have their own sections for RAM leaks and freezes.
4. **Easy first run.** Orca has 21 settings panes, plus tours and tips to explain them. Threadline's first run is "describe a feature" (WK-0).
5. **Crash reports that reach us.** Orca keeps crash dumps on the user's machine only. Threadline offers an opt-in, scrubbed upload.
6. **Clear release channels.** Orca's release candidates are reached by Shift-clicking a button. Threadline shows Stable and Beta channels, with a written changelog.
7. **It remembers work done elsewhere.** Orca runs agents; what they did lives in each terminal. Threadline collects sessions, commits and pull requests wherever they happen, Orca's worktrees included, and groups them by issue (WS-21), and can keep its whole record off a company repository (WS-20).

## Take before v0.1

| Idea from Orca | Threadline ID |
|---|---|
| Per-repo config file: setup script, gitignored files to copy (`.env`), default commands | WS-6 |
| Clean up old worktrees, with a "keep" mark | WS-7 |
| Restore windows, chats and tabs after a restart | APP-7 |
| Notify when an agent finishes or needs you: OS notification, Dock badge, sound, mute per feature | APP-8 |
| Command palette and quick jump (⌘K) | APP-9 |
| Show each agent account's rate limit and reset time | APP-10 |
| Listening ports per worktree: what a workspace's dev servers listen on, with a `ports` command for agents | APP-31 (covered; tied to features by process tree, with stop, open in the Browser pane and a notice when two features want one port) |
| A menu bar item with what waits on you, what runs and what failed, and a way to pause notifications | APP-32 (covered; a native menu, no popover window) |
| Know what agent CLIs started by hand in the app's terminals are doing (working, waiting, done) through per-agent hooks that report to the app | APP-28 (covered) |
| Have Codex trust the app's own hooks through Codex's app server (`hooks/list`, then `config/batchWrite` with the hashes Codex computed), so they run without the person finding Codex's trust prompt | APP-28 (covered: after the consent dialog or the **Trust in Codex** card, for Threadline's hooks only) |
| A browser agents drive from the CLI (snapshot with element refs, click, fill, screenshot, console, tabs, eval), shown live in the app where you can take over | WK-24 (covered; headless Chromium driven over the DevTools protocol, so it also works with no window) |
| The rest of Orca's browser commands: session profiles, device emulation, offline, colour scheme, headers and HTTP auth, check, focus, clear, drag, upload, download, dialogs, clipboard, storage, get, is, find, highlight, mouse | WK-29 (covered; secrets live in the keychain, the clipboard stays inside the page; Orca's extension commands are left out) |
| A simulator or emulator pane people and agents drive (`emulator list/attach/tap/type/gesture/button/rotate`), with an accessibility tree for agents | WK-28, CLI-14 (covered with `simctl`, `idb` and `adb`, so there is no helper to install; Orca's own helper can also turn a simulator and send two fingers, which these tools can't) |
| Split, zoomable, named terminal panes with GPU drawing, inline pictures, search and quick commands; `terminal list/read/send/wait/split/create/close` for agents | WK-26, WK-27, CLI-13 (covered; also MCP tools, and `wait --after` so earlier output never matches) |
| Switch a chat to the raw terminal and back | WK-8 |
| Drag files and images into the chat | WK-9 |
| Comment on diff lines, send them to the agent as one batch | BD-8 |
| AI-drafted commit message and PR text, then open the PR on GitHub | SH-5 |
| Failing CI checks and PR review comments go back to the agent | SH-6 |
| Checks of every open pull request on its row, with the failing job's log cut down and sent to the session | SH-10 |
| GitHub: start a feature from an issue, link PRs and checks | INT-1 |
| Run the same task on several agents or models in their own worktrees, compare them side by side and keep the best | BD-11 (covered) |
| Hibernate idle agents and wake them for the next message | APP-23 (covered; agent terminals and previews sleep after 15 min, 30 min or 1 h and resume their session when opened or sent text) |
| A prompt-cache countdown on a Claude session, so you send before it lapses | APP-33 (covered) |
| Memory diagnostics: Threadline's own processes, terminals and agents with their memory, and a report to copy | APP-34 (covered) |
| Check out only some folders of a big monorepo in a new worktree (sparse checkout) | WS-23 (covered) |
| Search the full text of every agent session, across repositories, from the app and the CLI | APP-30 (covered; also over MCP, and it opens the hit at the message) |
| Start a workspace from a pull request or issue address, and attach references (URLs, issue keys) to find work by | INT-9, INT-10 (covered) |
| Hand a session to another agent (or a fresh one) in the same worktree with a written handoff note, also when an agent hits its limit | BD-12 (covered) |
| Orchestration messages between agents (ask, report, reply, send, inbox), waking the recipient, and decision gates that hold a task until the person picks | BD-13, BD-14 (covered; one mailbox per lead feature, shown in the Workers view, with gate cards in Workers, All work and the Brief) |
| One list of MCP servers for every agent, and skills installed and shared in one place | APP-35 (covered; writes each agent's own settings with a diff and undo, secrets in the Keychain) |

## Take for operations before the first public release

| Idea from Orca | Threadline ID |
|---|---|
| Release by hand-started workflow: pick beta/patch/minor, refuse a lower version, tag, build per OS | OPS-1 |
| macOS signing and notarization; Windows signing via SignPath Foundation (free for open source) | OPS-2 |
| Auto-update with visible Stable/Beta channels; wait for running agents before installing | OPS-3 |
| Opt-in telemetry with a written "never sent" list; honour `DO_NOT_TRACK=1` | OPS-4 |
| Crash and hang capture; opt-in scrubbed upload (Orca keeps them local only) | OPS-5 |
| Issue templates (bug asks for OS and agent versions), SECURITY.md, CONTRIBUTING, Dependabot | OPS-6 |
| Homebrew cask (and beta cask), updated by CI | OPS-7 |
| Docs site with a "first feature in 10 minutes" page | OPS-8 |
| Curated CHANGELOG.md (Orca's README says the changelog is the real feature list but has none) | OPS-9 |

## Later

- Linear and Jira issues (INT-2).
- Multiple accounts per agent, with one-click switching.
- Agents keep running in a background process while the app is closed.
- Design Mode in the preview (WK-4), and notes pinned to elements of the running app that go to the agent as one batch (WK-29).
- SSH and remote machines.
- Plugins and themes.
- i18n.

## Being built

These were once listed under "Not doing". They're wanted after all, built in Threadline's own way:

- Bots in Slack, GitHub and Linear (INT-4 to INT-7). Unlike Orca's, which reach Slack through Orca Cloud, they run in the background service on your Mac: Slack over Socket Mode with your own app, GitHub through `gh`, Linear through its API.
- Mobile apps, cloud VMs and computer use.
- More agents beyond Claude Code and Codex, through the adapter interface.

## Not doing

- Desktop pet.
