# Changelog

All notable changes are listed here. Threadline follows [semantic versioning](https://semver.org/) once it reaches 1.0.

## Unreleased

### Added

- **Run all** on the Map (MAP-5): every screen with a journey command, or only the failing or out-of-date ones, runs one after another in the repository's run queue. The header shows “Running 3 of 17 · Budget · 2 failed so far” with **Stop**, and a summary links each failing run with **Run failing again**. Also in ⌘K and as `threadline map run --all`.
- The run panel follows whatever runs (QA-8): runs started by Run all, auto-runs, the CLI, automations or bots open it by itself and show their step on the screen's row; during Run all it moves screen to screen (**Stay on this screen** keeps it), and “Running · Budget · Watch” in the header reopens it. Frames fade over each other instead of blanking, and a journey command can serve a smooth MJPEG `stream` (`threadline live -- <command>` serves JPEG frames such as `idb video-stream --format mjpeg`).
- Live video of the simulator in the run panel (QA-8): when a journey command names the iOS simulator or Android device it drives (`device` in `manifest.json`, or a UDID in `live` or `target`), the run panel plays the device's screen as smooth H.264 video (about 28 frames a second on a booted iPhone simulator) instead of screenshots refreshed twice a second. The background service captures it with `idb video-stream --format h264` or `adb exec-out screenrecord`, shares one capture per device across viewers and back-to-back runs, and the panel falls back to screenshots if it can't play.
- When a map run, the checks, the preview or a cloud machine fails because something on this Mac is off or missing, a card says what and offers the fix (MAP-8): Docker Desktop off (**Start Docker**) or not installed (**Install with Homebrew**, **Get Docker Desktop**), the simulator shut down (**Start it again**), idb's simulator helper stopped (**Start it**), an Android emulator off, a CLI such as `maestro`, `gh`, `glab`, `op` or `doppler` missing (**Install**), or a port another program holds (**Stop** it). The card shows what will run before you press it, nothing starts or installs without your click, it shows progress (“Starting Docker… 12 s”) and runs the step again once the Mac is ready. **Always start Docker when a run here needs it** is an opt-in per repository. Journey commands can name what they need with `needs` in `manifest.json`.
- Cloud workspaces (CLD-1–4): **Cloud** at the top of a feature moves it to a machine made with your own Docker, a remote host you added, GitHub Codespaces, Fly.io, Daytona or E2B. The feature folder goes up before each message, the agent runs there with its output in the chat, and its changes come back when it finishes. The bar shows uptime and cost so far, stops the machine after the idle time you pick, and **Bring it to this Mac** deletes it.
- Computer use (QA-11–13): agents drive desktop apps on this Mac with the `threadline-computer` tool after you allow each app; every action shows in the chat with its screenshot and a replay, kept as run evidence, and journey commands can use the same tool as steps, with a starter journey command for macOS apps in Repository setup.
- Phone companion (MOB-1..6): turn it on in Settings → Phone and pair a phone with a QR code. The background service serves a phone web app over HTTPS on your local network, with this Mac's own certificate: the feature list, inbox, a feature's chat (reply, answer, allow a command, approve the spec, stop), screen checks with screenshots, and agents. Notifications reach the phone through Web Push; Tailscale is an opt-in way in from elsewhere.
- Bots in Slack, GitHub and Linear (INT-4 to INT-7): mention `@threadline` in Slack, or comment it on a GitHub issue or pull request or a Linear issue, to start a feature from there. The bot replies in the thread with the agent's questions (buttons in Slack), approves and builds, opens the pull request and posts checks and the merge. Everything runs in the background service on your Mac: Slack over Socket Mode with your own app made from a manifest, GitHub through `gh`, Linear with your API key. Settings → Bots sets each bot's repositories, who may ask and whether it may build, plus asking you first, the agents-at-once limit, an off switch and an activity log. Each bot replies in English or Korean, and a comment on a pull request builds on top of its branch.
- Projects group repositories such as a web app and its API; a feature can span them with one folder per repository on the same branch, one chat, the agent working in every folder, changes and checks per repository, and pull requests that link to each other, merge together and have their checks watched (WS-14).
- Remote hosts over SSH: add a host from `~/.ssh/config`, and Threadline installs its background service there, reaches it over a forwarded socket, opens repositories on the host and runs agents, terminals and checks there, reconnecting by itself after a drop; Settings and the sidebar show each host's state and latency. Remote features open in VS Code or Cursor through Remote-SSH or in Terminal over `ssh -t`, previews come through an `ssh -L` port forward, dropped files are copied to the host, and the app ships static Linux builds of the service for x86_64 and arm64 hosts (RMT-1).
- Preview browser tools (WK-14): an address bar with back, forward and reload; phone, tablet, desktop and custom sizes with rotate; browser profiles per repository with their own cookies, shared with screen captures; import a site's cookies from Chrome, Arc, Brave, Edge or Safari; a console with an error count that sends errors to the agent; and the Web Inspector.
- Secrets and environment (WS-13): variables for the preview, checks, journeys, deploys and agent runs from the keychain, 1Password `op://` and Doppler `doppler://` references, plain values or `.env` files picked per feature; each variable says whether agents get it. Secret values are masked in run logs, deploy logs, check output, the terminal and the chat.
- More agents (APP-18): Gemini CLI, OpenCode, Aider, Cursor Agent, Amp, Qwen Code, Goose, Copilot CLI and Crush run through one generic driver configured in YAML. Settings → Agent CLIs shows how to install the missing ones, and **Custom command…** adds any other CLI, with **Try it on a sample** before saving. The message box lists their models (asked from the CLI where it can say), and Amp takes messages mid-run through its JSON input.
- Agent CLI updates (APP-19): each agent's installed and newest version, and **Update** runs `brew upgrade`, `npm install -g` or the agent's own updater, whichever fits how it was installed.
- Themes (APP-20): Solarized light and dark and High contrast, and **Import theme…** for a JSON of `--tl-*` colors or a VS Code color theme, previewed with a contrast check.
- Plugins (APP-21): programs that run beside the background service, talk to it over its socket with only the methods their permissions open, and add ⌘K commands and a sidebar panel. Feature pulse ships as an example; the API is in docs/plugins.md.

- **Resources** (Agents → Resources): CPU and memory of every agent run, agent terminal, terminal, preview server, command and journey run, grouped by feature, plus the background service, this Mac's memory and free disk, and the disk each feature folder takes. The sidebar shows Threadline's CPU and memory and warns when the Mac runs short of memory (APP-22).
- Idle preview servers and agent terminals hibernate after 15 minutes, 30 minutes (the default) or an hour, keeping their sessions; opening them wakes them with `claude --resume` or `codex resume`. Running agents never hibernate (APP-23).
- Dictation in the chat: hold ⌥Space or the microphone button to talk, tap to start and stop; English and Korean, turned into text on this Mac (WK-23).
- Codex is a first-class agent: its steps, file changes, plan and token use show in the chat, the next message resumes the same Codex session, and **Continue in Terminal** opens it in Codex.
- Switching the agent mid-thread hands the new agent a short summary of the thread, built from the thread itself.
- A Codex command that failed because its sandbox had no network shows under **Not allowed yet**, where you can allow the network once or always in the repository.
- Open a feature's folder in VS Code, Cursor, Zed, Xcode, JetBrains IDEs (IntelliJ IDEA, WebStorm, PyCharm, GoLand, RustRover, Android Studio), a terminal (Terminal, iTerm, Ghostty, Warp) or Finder from the top of the feature or ⌘K, with a default app in Settings → This Mac (WS-10).
- Keep the Mac awake while agents work, always, or never; the background service holds `caffeinate` and the sidebar says when (APP-11).
- Heavy folders such as `node_modules` go into each new feature folder before the setup command runs, each as a clone (APFS) or a link (WS-11).
- Agent runs keep your MCP servers, skills, subagents and commands while leaving out your hooks, plugins and permission rules; Settings lists what agents can use and can bring in everything. Tools the agent was refused show in the chat with Allow once, Always in this repository and, for MCP tools, all of that server's tools; servers can also be allowed from Settings, one by one or all up front (APP-12).
- New feature folders start from a freshly fetched `origin/main` instead of the main checkout's HEAD. **Branch from** picks another local or remote branch, or a commit SHA; pull requests go into the picked branch.
- "N commits behind main · Update" on a feature merges main into its branch; conflicts undo the merge and can be sent to the agent with the files listed.
- Finish pull requests in the app: merge (squash, merge commit or rebase, remembered per repository), merge when checks pass, open as a draft and mark ready for review.
- The daemon watches open pull requests and marks the feature shipped when GitHub merges it, even with the Ship step closed.
- Stacked pull requests (SH-8): **Branch from → On top of a feature** starts a feature on another feature's branch and opens its pull request into it. When the one below merges, the ones on top are replayed onto main, pushed and retargeted by themselves. The feature list marks stacked features and the Ship step shows the stack.
- Review comments on the Ship step (SH-9): conversations with file and line, reply, comment, resolve and reopen, reactions, **Draft a reply** (the agent drafts it without changing code; you edit and send), and **Ask agent to change it** for one conversation. The stack card shows draft, auto-merge and checks for each pull request in the stack.
- GitLab, Bitbucket Cloud, Azure DevOps and Gitea / Forgejo next to GitHub (INT-3), picked from the `origin` remote and connected in **Settings → Git hosts** with tokens kept in the keychain.
- Notifications and inbox items when the agent asks a question or needs permission mid-run, when CI fails on a pull request, and when it's merged or closed. Inbox rows can be marked unread.
- Plan limits per agent account (APP-10): the 5-hour and weekly limits of Claude Code and Codex with their reset times on the Agents screen, a short reading next to the agent in the message box, and runs stopped by a limit say "Hit the rate limit, resumes 14:20" and go on by themselves after the reset.
- A real terminal in the workspace: shells in the feature folder with tabs and split panes, find, clickable links and the text size from Settings. The background service owns them, so they keep running when the window closes, and tabs come back after a restart with each pane's earlier output shown dimmed above the new shell.
- Continue a chat's agent session in a terminal pane, or start another Claude Code or Codex session next to it in the same folder.
- Model and effort picker in the chat, with Claude Code's fast mode: the pick stays with each feature, and one click makes it the repository default (WK-10).
- A context gauge beside the model picker, from the token use Claude Code and Codex report (WK-11).
- Paste images into the chat, mention files with @ and a fuzzy search of the feature's folder, bring back earlier messages with ↑, and find in the chat with ⌘F (WK-12).
- Saved prompts per repository, kept in the app data so every window sees them: save one from the chat, insert it from the bookmark menu, by typing / or from ⌘K (WK-13).

- Several accounts per agent (APP-13): Settings → Accounts adds Claude Code and Codex accounts in their own folders with the agent's sign-in in a terminal inside the app (or Terminal.app), shows each account's plan and limits, picks one per feature or by default, and moves a run that hits its limit to the next ready account with its session (or a written handoff when the session can't follow). Paused runs go on with whichever account is ready first.

- A better diff on the Build step (BD-5): split or unified, colours by language, wrap, unchanged lines folded with expand, hide whitespace, a file tree with Viewed marks kept per feature, and ] [ J K V to move through files and changes. Big diffs only draw the lines on screen. **Since last review** shows only what changed after you last marked every file viewed. The agent can leave notes on lines it changed, shown under those lines. Changed images compare side by side or with a swipe. Line comments work in both layouts (BD-8).
- Commit by hand from the Build step (BD-9): staged and unstaged files, stage a file or single parts of it, amend the last commit, and **Write it for me** following a commit recipe set per repository. Branches not yet pushed are renamed after the feature title (Korean titles spelled out in Latin letters), or kept as `thread/feat-n` when that's turned off. Ship still commits whatever is left.
- Settings → Keyboard shortcuts (APP-14): every command with its keys, change any of them with a conflict check, reset one or all, or start from the Default, VS Code or Vim set; kept in `keybindings.json` in the app data folder. New shortcuts: ⌘J jump to a feature, ⌥↓ next feature that needs you, ⌘, settings, ⌘⇧] and ⌘⇧[ for stage tabs, ⌃` for the terminal and ⌘⇧J between chat and terminal.
- A `threadline` command line on the same connection as the app: list, start and show features, send messages, stop, approve specs, run checks, ship, run map screens, open, read and type into terminals, and wait for an agent, a feature's checks or a map screen, with `--json` everywhere. Settings → Command line installs it on the PATH (CLI-1, CLI-2).
- Orchestration: agents in Threadline runs have the command and a short guide, so a lead agent can start worker features with another agent (`--parent FEAT-n --agent codex`), wait for them, answer their questions and apply their changes. Workers can start workers three levels deep, wait for other workers with `--after`, and queue when the agents-at-once limit (Settings → This Mac, 3 by default) is reached. The **Workers** view shows the tree, each worker's state, questions you can answer in place, and the lead's log (CLI-3 to CLI-5).
- Automations (APP-15): prompts that run on a schedule (presets or cron), on a push to a branch or when a pull request opens, each in its own feature folder, with checks and a draft PR when done, run history, pause per Mac, Run now, a choice for times missed while the Mac slept, waiting or skipping near the plan limit, and a cap on agents at once. Shared through `threadline/config.json`; the background service runs them with the window closed, and Settings → This Mac can start it at login.

### Changed

- Listing a feature's changes no longer stages everything in its folder, so what you stage by hand stays as you left it.
- Opening a pull request no longer counts as shipped: the Ship stage waits until the pull request is merged.
- Queued messages sit above the message box, where you can edit, reorder or remove them, and **Send now** sends the queue while the agent works: into Claude Code's running session, or by stopping the run and sending it as the next turn (BD-6).
- Files on each feature (FI-1 to FI-5): an explorer of the feature's folder with changed-file badges, ⌘P quick open with fuzzy search and `path:line`, a CodeMirror editor that saves with ⌘S and asks before overwriting the agent's changes, Add to chat for a file or selected lines, and viewers for images, PDF, Markdown, Mermaid and CSV. Create, rename, move by dragging and delete (with 10 s undo and a Recently deleted list) in the tree, files dropped from Finder copied into a folder, per-tab undo history, before/after compare for changed images, and pan and zoom on diagrams.
- Rewind the chat, the files or both to before a message, with a list of the files that change and 10 minutes to undo; fork a reply into a new feature with its own folder and branch; `/compact` and `/clear` for the agent's session (WK-20).
- Session history: every Claude Code and Codex session of the repository, including ones started in a terminal or editor, with search, a reader, and continue in a feature, for both agents (WK-21). Rewinding or forking a Codex chat starts a new thread told the chat up to that point.
- Helpers: the agent's subagents and background commands show above the chat with their task, steps and result, and can be stopped one by one (WK-22).

### Fixed

- An app built with `pnpm app:install` no longer asks for access to Desktop or Documents after every rebuild or update from source: the build signs the app and the programs inside it with one local identity (`scripts/local-signing.sh`), so macOS keeps the permission. The background service also no longer reads every recent repository when it starts; it opens only the ones known to have automations.

- **Run** on a screen that's already running opens its panel instead of showing an error.
- A feature-qa blocker card whose fix was given only in part (`ctl.mjs … down`) now offers **Fix it and run again** with the whole command from the journey, and never shows a broken command.
- Shutting down or swapping the background service no longer kills helpers that a finished journey command left running, such as the simulator's `idb_companion`; only commands still running are stopped.
- The phone companion listens only on this Mac's private addresses and loopback, not on every network interface, and moves to the new address when you change networks.
- Design options the agent drew no longer count as the Build step's changed files.
- The sidebar's memory warning says it's the Mac that is short of memory, and that the number is what Threadline uses.
- Repository setup reads the preview port from the start script or the server file it runs (`--port`, `PORT ?? 4173`, `.listen(…)`) instead of guessing 8080.
- **Check against the spec** now runs read-only, as it says: the agent can no longer change files while it checks the done-when items.
- Choosing Korean now reaches the text the background service writes (stage notes, errors) right away, and the service keeps the language after a restart.
- A repository's default agent in Repository setup is the one a new feature's chat starts with.
- A message typed while the previous one is still being sent is kept in the chat box instead of being cleared.
- The sidebar says "Looking for agents…" while it checks, instead of "No agent found".
- Plan limits an agent reports during a run show on the Agents screen even when its account can't be read (signed out, API key).
- A run that stopped at a plan limit no longer shows the agent's raw limit message under the reply; a reply's file chips no longer grow with files you edit afterwards.
- `threadline` given only `THREADLINE_SOCKET` says nothing answers there instead of starting a service with that folder as its data.
- Stage notes under the feature steps wrap to two lines instead of cutting off after a few letters; "1 of 1 step passed" in release smoke runs.
- Repositories on a remote host now get their secrets: keychain values are kept in this Mac's keychain and 1Password and Doppler references are read on this Mac, then handed to the host's service in memory (never written on the host) when the repository is first used after connecting, so agents, checks, the preview, journeys and deploys there get them, masked as on this Mac (WS-13, RMT-1).
- Cloud: a stopped Docker Desktop now shows "Docker isn't running." with `open -a Docker` to copy, instead of looking uninstalled when Threadline was opened from Finder. Docker and the other providers' checks give up after a few seconds ("Docker isn't answering"), so a hung CLI no longer holds the Cloud panel, and only the last line of what a CLI said is shown.
- `THREADLINE_KEYCHAIN` now moves every keychain item Threadline owns (environment secrets, git host tokens, Linear and Jira keys, bots), so a test copy of the app no longer reads or overwrites the real ones.
- A release that finished or paused for approval while the release list was being read could be marked "Stopped when Threadline closed", and cancelling a release that had just ended said it was cancelled.
- An agent that ends without a word (killed by a signal, or quitting with an error code and nothing on stderr) no longer ends its run silently: the thread, and any bot conversation, says how it ended, such as "Claude Code was stopped (signal 15) before it finished."

## 0.1.0

### Added

- Spec → design → build → checks → ship for each feature, with Claude Code or Codex working on its own branch and folder.
- Agent spec review with questions to click, done-when progress, and an agent check against the spec.
- Ask the agent about the spec before approving it; suggested done-when items and decisions go into the spec with one click.
- Message the agent while it works: Claude Code gets the message in the running session, Codex gets it as the next turn, with queued messages you can cancel.
- Design stage: three options per round, a designs library per repository, and a design system you can learn from code, fork from Material 3, Carbon, Primer, Fluent 2 or Ant Design, and edit.
- Preview, terminal, diff line comments and file attachments in the workspace.
- Pull request text drafted from the work, CI and review feedback sent back to the agent, a ready-to-merge checklist and a timeline.
- Settings, an agents page with spend, feature folder housekeeping, and clone from GitHub.
- Features from GitHub, Linear and Jira issues.
- A feature map of screens, journeys and health.
- A Docs screen: browse and search the repository's Markdown docs (with coloured code), have an agent draft doc changes for a shipped feature (by hand, or after every ship when turned on in Repository setup), then accept, edit or dismiss them. Accepted changes ship as their own docs feature.
- Screen checks on a feature's Checks step: the journeys of the screens it changes run in its folder, with every step's screenshot.
- Auto-runs (off by default): after the agent builds, changed screens run one at a time in a per-repository queue you can stop or trim; a failure warns before ship and doesn't block it.
- Compare a run with the last passing run of the same screen, side by side, with a "changed" tag on each step that differs.
- Releases with your own deploy commands: environments in Repository setup, a build → deploy → health check → smoke run pipeline with logs, promote to production after a confirmation, a release note drafted from the shipped features, branch previews, history and roll back.
- A click-through prototype of the map's last passing runs, viewed in the app or exported as one HTML file.
- Starter journey commands in Repository setup: Playwright for web, plus iOS Simulator, Android and Maestro scripts, each writing step screenshots and `manifest.json`.
- ⌘K palette, light and dark themes, notifications and a Dock badge.
- Design canvas: options side by side with pan, zoom and fit; a message aimed at one option revises only it and keeps its earlier versions (WK-6).
- Pinned comments on design options from people and agents, resolved one by one or sent to the agent as one batch (DS-3).
- Pick an element in the preview and talk about it: its selector, text, box and a screenshot of it as it looks now go to the agent with your message (WK-4).
- Automatic updates with Stable and Beta channels, and updates from source for apps built with `pnpm app:install`.
- Pinned features in the sidebar, per repository, reordered by dragging.
- Crash and hang reports kept on this Mac, listed in Settings → Privacy with what each contains, scrubbed of paths, repository names, emails and tokens, and reported only through a GitHub issue you submit.
- A docs site built from docs/ with a "first feature in 10 minutes" page, published to GitHub Pages.
