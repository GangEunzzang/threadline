# Threadline features

The single list of what Threadline does. Every screen, issue and PR points back to an ID here.

**Status**
- `mockup` — designed on the canvas, no code yet
- `built` — works end to end in the app
- `prototype` — partly built; the note says what is missing
- `planned` — agreed, not designed yet
- `later` — after v0.1

**Mockup canvas:** https://claude.ai/artifact/29S9x6NjDgC6RPkXAz54jG
(The canvas uses an imaginary shop, `my-shop-api`, as sample data. "Coupons in cart", "Low-stock alerts" and the like are that shop's features, not Threadline's.)

## WS · Workspace

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| WS-8 | Setup assistant: detect agents, checks, preview, app folder, design system and GitHub; save to threadline/config.json | 34 · Setup | built (app folder and paths to leave out limit the map draft and design scans) | v0.1 |
| WS-9 | Sample project with a getting-started guide panel, shortcuts sheet and user guide | 35 · Guide | built | v0.1 |
| WS-1 | Open a local git repository | 1 · First run | built | v0.1 |
| WS-2 | Clone a repository from GitHub | 1 · First run | built (owner/repo or URL, then pick a folder) | v0.1 |
| WS-3 | Recent repositories | 1 · First run | built | v0.1 |
| WS-4 | Detect installed agents (Claude Code, Codex, Gemini CLI) | 1 · First run | built (Claude Code, Codex, and the generic-driver agents of APP-18 found on PATH) | v0.1 |
| WS-5 | Repository settings: default agent, QA command | — | built | v0.1 |
| WS-6 | Per-repo config file: setup script, gitignored files to copy, default commands | 27 · Settings repo | built (setup command and files to copy into each new feature folder) | v0.1 |
| WS-10 | Open a feature folder in an editor, a terminal or Finder; default app setting | — | built (VS Code, Cursor, Zed, Xcode, IntelliJ IDEA, WebStorm, PyCharm, GoLand, RustRover, Android Studio, Terminal, iTerm, Ghostty, Warp and Finder when installed, found in the Applications folders or by bundle id; header menu grouped by editors and terminals, and ⌘K; opening makes the folder if needed) | v0.1 |
| WS-11 | Share heavy folders (`node_modules`, `.venv`) with each new feature folder | 27 · Settings repo | built (per folder: Clone with `cp -c`, falling back to a link, or Link; before the setup command) | v0.1 |
| WS-7 | Clean up old worktrees, keep marked ones | 27 · Settings repo | built (keep, remove one, remove all shipped; folders come back on the next run; a folder made before the first run, such as for an imported design, is listed too) | v0.1 |
| WS-13 | Secrets and environment: variables for the preview, checks, journeys, deploys and agent runs; secret values in the macOS keychain or read from 1Password (`op://`) or Doppler (`doppler://`); `.env` files picked per feature; secret values masked in run logs, deploy logs, the terminal and chat | 58 · Preview tools | built (settings and file picks kept in app data on this Mac, not shared with the team; agents get only the variables marked for them, by default those that aren't secret, and a 1Password or Doppler value that can't be read is left out of an agent run instead of stopping it; masking covers values Threadline knows: keychain values, 1Password and Doppler values once read, and `.env` names that look secret or were marked; for a repository on a remote host, keychain values stay in this Mac's keychain and 1Password and Doppler references are read here, then lent to the host's service in memory only) | v0.4 |
| WS-14 | Multi-repo projects: group repositories (web + api) into a project; a feature spans several of them with one folder per repository on the same branch, one chat, the agent working in every folder, changes and checks per repository, and linked pull requests merged together | 60 · Gaps · Remote | built (projects kept in the app data on this Mac; the agent gets the other folders through `--add-dir` and a note naming them; ship commits each folder and merges locally, or opens one pull request per repository that links to the others; merging the feature's pull request merges the linked ones with the same style; the daemon watches each linked pull request's checks and merge with the feature's own, and **Send to agent** includes their failing checks. Not yet: a feature can't take in a repository on another machine) | v0.4 |
| WS-12 | Feature folders start from the freshly fetched default branch; "Branch from" another local or remote branch or a commit; "N commits behind · Update" merges it in, conflicts go to the agent | 2 · New feature | built (fetches with a 30 s limit and falls back to the last fetched state offline; a commit SHA must already be in the repository after the fetch) | v0.4 |
| WS-15 | All work: every feature in every sidebar repository on one page, grouped by repository, one line each (status, ID, title, what's next, who's on it, branch or pull request, last activity), filters **Needs me**, **Running**, **In review**, **Done**, ↑↓ and Enter to open a feature in its repository; top sidebar entry with a count of what waits on you everywhere, ⌘0 and ⌘K; the Dock badge counts every repository | — | built (live through the thread events each repository already sends; a repository that can't be read shows what failed with **Try again**; not the default start page, Features still is) | v0.4 |
| WS-16 | Done inbox: builds, design rounds, checks, pull requests opened and merged, CI results and map runs that ended in the last two weeks across repositories, newest first, unread until reviewed; select rows to open their pull requests, ship the ones ready to ship as pull requests, mark reviewed or archive (with undo); **Mark all reviewed**; sidebar count of unread | — | built (`work.finished` per repository reads the feature threads and the map's repository runs; read, unread and archived marks are kept on this Mac only) | v0.4 |

## RMT · Remote

Repositories on other machines, reached over SSH.

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| RMT-1 | SSH hosts: add a host from `~/.ssh/config` (test shows its system and agents), run Threadline's background service on it under your account (installed or upgraded over SSH to match this build), reach it over an SSH-forwarded socket, open repositories there and run agents, terminals and checks on it with the repository's secrets from this Mac; reconnect after drops; state and latency in Settings and the sidebar | 60 · Gaps · Remote | built (uses your `ssh` and its config, keys and agent; macOS hosts with this Mac's CPU get this build's service, Linux hosts (x86_64, arm64) a static build shipped inside the app; reconnects with a growing wait up to 30 s; runs and terminals live on the host, so they keep going while disconnected. **Open in** VS Code or Cursor through Remote-SSH, or Terminal through `ssh -t`; the preview's port (and the element picker's) is forwarded with `ssh -L`; files dropped into the chat or the Files explorer are copied to the host first. Not yet: **Continue in Terminal.app** for a remote agent session) | v0.4 |

## FL · Feature list

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| FL-1 | Features grouped by Needs you / In progress / Shipped | 2 · Features | built | v0.1 |
| FL-2 | Five-step thread on every row | 2 · Features | built | v0.1 |
| FL-3 | Tabs: All, Needs you, Agents running, Shipped | 2 · Features | built | v0.1 |
| FL-4 | Pinned features in the sidebar | all screens | built (pin from a feature row, the feature screen or ⌘K; drag or ⌥↑/⌥↓ to reorder; saved per repository in app data) | v0.1 |

## WK · Workspace

Where people actually work: chat with the agent on the left, the work itself on the right. Every stage happens here; the stage screens summarize it.

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| WK-0 | Start a feature by describing it in chat (text, screenshot, issue link, map screen) | 12 · New feature | built | v0.1 |
| WK-1 | Chat with the agent through every stage, with plan, steps and file changes inline | 13 · Workspace | built (spec review, design and build in one chat; the agent’s plan shows as a checklist) | v0.1 |
| WK-2 | Agent questions as click-to-answer cards that pause the run | 13 · Workspace | built (answers become spec decisions) | v0.1 |
| WK-3 | Live preview of the app running from the feature branch | 13 · Workspace | built (runs the preview command in the feature folder, shown once it answers; previews and commands stop with the background service, and one a killed service left running is stopped before the preview starts again) | v0.1 |
| WK-4 | Pick an element in the preview and talk about it | 13 · Workspace | built (http:// and https:// previews through a local proxy that adds the picker; the screenshot is drawn by the page as it looks right now, and falls back to a fresh load when the page can't draw itself; images from other sites can be missing from it) | v0.2.1 |
| WK-5 | Code tab: changed files, diff, agent notes on lines | 14 · Workspace code | built (comments on lines; agent notes from the build reply shown under their lines) | v0.1 |
| WK-6 | Design tab: canvas of variants, edited by chat | 15 · Workspace design | built (pan, zoom, fit; a message aimed at one option revises only it and keeps earlier versions) | v0.2.1 |
| WK-7 | Terminal tab | 21 · Terminal | built (real shells in the feature folder: tabs, split right/down, drag to resize, find, links, copy/paste, text size from Settings; they keep running when the window closes and come back after a restart; extra Claude Code or Codex sessions in panes. After the background service restarts, shells start fresh under their earlier output, shown dimmed as plain text) | v0.1 |
| WK-8 | Switch a chat to the raw terminal and back | 21 · Terminal | built (Continue this chat here resumes the agent session in a pane; Terminal.app stays as an option) | v0.1 |
| WK-9 | Drag files and images into the chat | 22 · Drop files | built (drop or attach; the agent gets read access to their folders) | v0.1 |
| WK-10 | Model, effort and fast-mode picker per chat, with a repository default | 13 · Workspace | built (Claude Code `--model`/`--effort`, fast mode through `--settings`; Codex gets `model` and `model_reasoning_effort` as `-c` settings, models read from Codex's own model cache; the pick stays with the feature, the default lives in `threadline/config.json` and also applies to design, spec and docs runs) | v0.2 |
| WK-11 | Context-window gauge beside the model picker | 13 · Workspace | built (Claude Code: tokens of the latest main-conversation reply, window from its result; Codex: last model call and window from its session file, shown when a turn ends) | v0.2 |
| WK-12 | Composer helpers: paste images, @ file mentions, ↑ recall, ⌘F find | 13 · Workspace | built (pasted images saved under `.threadline/attachments/` and attached like dropped files; mentions are ranked by the daemon's file index (`files.search`, shared with quick open) over the feature folder's files, tracked and new but not ignored) | v0.2 |
| WK-14 | Preview browser tools: address bar, back, forward, reload; phone, tablet, desktop and custom sizes with rotate; browser profiles per repository with their own cookies, shared with screen captures and Sign in first; import a site's cookies from Chrome, Arc, Brave, Edge or Safari; console with an error badge, sent to the agent; the web inspector | 58 · Preview tools | built (cookies the app sets are kept by the preview's proxy per profile, so they also reach https pages and captures; cookies a page sets from its own script are kept under a name prefix per profile and the page only sees its profile's; Chromium imports pick any of the browser's profiles, Safari needs Full Disk Access; the inspector is the window's own, with the preview inside it, not a panel per preview) | v0.4 |
| WK-13 | Saved prompts per repository, inserted from the composer, / and ⌘K | 13 · Workspace | built (kept in the repository's app data on this Mac, shared by every window; not shared with the team) | v0.2 |
| WK-20 | Rewind to a message (chat, files or both, undo for 10 minutes), fork a reply into a new feature, `/compact` and `/clear` | 43 · Rewind | built (the folder is saved as a git commit before each run and before each message sent mid-run; rewinding part-way, forking and `/compact` use Claude Code's `--resume-session-at` and `--fork-session`; `/compact` and `/clear` typed while the agent works run when it finishes; Codex can't resume part-way, so a Codex rewind or fork puts the files back and starts a new thread told the chat up to that point; `/compact` is Claude Code only) | v0.4 |
| WK-21 | Session history: browse, search and read every agent session of the repository, wherever it started, and continue one in a feature | 44 · Sessions | built (Claude Code and Codex sessions; a Claude Code session goes on in a copy, a Codex thread is resumed as it is, so later turns land in the same thread) | v0.4 |
| WK-22 | Subagents and background commands as helpers: a strip above the chat, each helper's task, steps and result, stop one | 45 · Subagents | built (Claude Code; Message it stays off because Claude Code takes messages for a subagent only from its own app (`send_task_message` is refused in print mode); background commands end with the run, and a run ends without waiting for subagents started in the background) | v0.4 |
| WK-23 | Voice dictation in the chat: hold ⌥Space or the microphone button to talk, tap to start and stop, Esc cancels; English and Korean on this Mac; optional send on release | 59 · Resources | built (a small Swift helper: Apple's SpeechAnalyzer on macOS 26 and later, which downloads the language model once; on macOS 12 to 15 on-device `SFSpeechRecognizer`, which asks for Speech Recognition permission; the microphone permission comes from macOS on first use. Auto follows the app language) | v0.4 |

## SP · Spec

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| SP-1 | Spec document: problem, who, done-when criteria, out of scope | 3 · Spec | built (Done when · Out of scope · Decisions) | v0.1 |
| SP-2 | Agent reads spec and code, asks about gaps as click-to-answer questions | 3 · Spec | built | v0.1 |
| SP-3 | Approve spec; blocked while questions are open | 3 · Spec | built | v0.1 |
| SP-4 | Ask the agent about the spec | 3 · Spec | built (before approval; read-only answer in the chat, suggested done-when items and decisions added with one click) | v0.1 |
| SP-5 | A spec drafted from one line: problem, who, done-when, out of scope, screens picked from the map (new ones marked), draft journeys, risks, and open questions to click | 3 · Spec | built (starts by itself when a feature is created from a request without sections, or with **Draft the spec**; replaces the spec only while it is still the bare request) | v0.4 |
| SP-6 | The spec as a document, always reachable: sections, a rail with live done-when status, journey results, affected screens with screenshots, decisions, and a version history with a diff | 3 · Spec | built (versions are the request, the agent's draft, bursts of edits and the approved one; an approved spec can't be edited yet, so later versions come only from reopening) | v0.4 |

## DS · Design

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| DS-1 | Add mockup variants from an image, a Figma link, or have an agent generate one | 7 · Design | built (agent options, or an image such as a screenshot or Figma export; Figma links go in the direction) | v0.1 |
| DS-2 | Spec coverage: which done-when criteria each variant shows | 7 · Design | built (each option says which done-when items it shows) | v0.1 |
| DS-3 | Pinned comments on a mockup, from people and agents | 7 · Design | built (pins kept in the thread; agents return them in a pins block; open pins go to the agent as one batch) | v0.2.1 |
| DS-4 | Approve one variant; it becomes the build reference | 7 · Design | built | v0.1 |
| DS-6 | Designs library: every designed screen in the repo, grouped by status | 31 · Designs | built | v0.1 |
| DS-7 | Screen history and design vs the running app, captured with a local browser | 32 · Screen | built (side by side; differences are not listed yet) | v0.1 |
| DS-8 | Design system learned from the code: tokens, components, usage, values outside the system | 33 · Design system | built | v0.1 |
| DS-9 | Start from an open-source system (Material, Carbon, Primer, Fluent, Ant) or import tokens | 36 · Starting point | built | v0.1 |
| DS-10 | Token editor with live preview and contrast check | 37 · Editor | built | v0.1 |
| DS-11 | Options as a comparison board: side by side, fit or actual size (1280px), a coverage chip per done-when item, pins, **Pick this**, and the picked option next to the screen as it is now | 7 · Design | built (the canvas stays one click away; the before is the screen's latest map screenshot, so it needs a map run) | v0.4 |
| DS-12 | Designs library as a gallery grouped by map screen, with thumbnails, version scrubbing, the shared tree and filters, and Unsorted with **File under…** | 31 · Designs | built | v0.4 |

## BD · Build

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| BD-1 | Run the agent on its own branch and worktree | 4 · Build | built | v0.1 |
| BD-2 | Choose the agent: Claude Code or Codex | 4 · Build | built (Codex runs `codex exec --json`: steps, file changes, plan, tokens and plan limits; the same thread resumes on the next message and in Terminal; switching agents hands over a summary of the thread; a command refused the network shows in the refused-tools card (Codex's sandbox reports no other refusals in `exec --json`); Codex can't take messages mid-run and reports no cost) | v0.1 |
| BD-3 | Run log with steps and durations | 4 · Build | built (steps grouped in chat) | v0.1 |
| BD-4 | Progress per done-when criterion | 4 · Build | built | v0.1 |
| BD-5 | Changed files and diff | 4 · Build, 51 · Better diff | built (split or unified, colours for 16 languages, wrap, unchanged lines folded with expand, hide whitespace, file tree with Viewed marks kept per feature, ] [ J K V to move, only visible lines drawn; "since last review" from the last time every file was marked viewed; agent notes on lines from a notes block in the build reply; changed images side by side or with a swipe) | v0.1 |
| BD-6 | Message the agent while it works | 4 · Build | built (Claude Code: delivered into the running session; Codex and messages with files: queued as the next turn; the queue above the composer edits, reorders and removes them; Send now delivers plain messages into Claude Code's session, otherwise stops the run and sends the queue as the next turn; Stop keeps them; not during spec review) | v0.1 |
| BD-7 | Stop a run | 4 · Build | built | v0.1 |
| BD-8 | Comment on diff lines and send them to the agent as one batch | 23 · Review comments | built (in split and unified layouts; removed lines are sent as such) | v0.1 |
| BD-10 | Build progress: the run's plan and timed steps, done-when items as they're met, the changed files as a tree with +/− counts, and the screens the feature changes with their latest screenshot | 4 · Build | built (the screen card shows the latest screenshot and a running run's step; the live video stays in the run panel) | v0.4 |
| BD-9 | Commit by hand: staged and unstaged changes, stage files or parts, amend, a drafted message from a per-repository recipe, branches renamed after the feature title | 55 · Shortcuts and commit | built (new and deleted files go in whole; amend is refused once the commit is pushed or the feature has shipped) | v0.4 |

## QA · Check

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| QA-1 | Run the repository's test command on the feature branch | 5 · QA | built (suggests npm/pnpm/yarn/cargo/go/pytest/make) | v0.1 |
| QA-2 | Results grouped by done-when criterion | 5 · QA | built (agent checks each Done when item, read-only) | v0.1 |
| QA-3 | Screen checks with screenshots | 5 · QA | built (the screens a feature changes run in its folder from its Checks step; runs and step screenshots grouped per screen) | v0.2 |
| QA-4 | Send a failure back to the agent | 5 · QA | built | v0.1 |
| QA-5 | Accept a failed check by hand | 5 · QA | built (mark as verified) | v0.1 |
| QA-6 | Read step evidence from journey runs: `THREADLINE_RUN_DIR`, `manifest.json`, runs kept per repository | 8 · Feature map | built (last 20 runs plus the last passing one, in `.threadline/runs/`) | v0.2 |
| QA-7 | Runs tab: run list, step strip with failures first, full-size step, send the failed step back with its screenshot | 8 · Feature map | built (to the feature changing the screen, or a new feature) | v0.2 |
| QA-9 | Compare a run with the last passing run of the same screen, side by side, with a "changed" tag per step | 8 · Feature map | built (changed = result differs, step new or gone, or over 1% of screenshot pixels moved by more than 24 of 255; PNG and JPEG are compared by pixels, other formats by bytes) | v0.3 |
| QA-10 | Starter journey commands per stack: setup finds the stack and offers a command that already writes `manifest.json` (Playwright for web, `xcrun simctl`/idb for iOS Simulator, adb for Android, Maestro), shows the file and writes it only after you confirm | 34 · Setup | built (all four run end to end from the map: Playwright in Chromium, simctl/idb on an iOS simulator, adb and Maestro 2.13 on an Android emulator) | v0.4 |
| QA-11 | Computer use for agents: the `threadline-computer` tool opens a desktop app, lists its windows, reads its accessibility tree, clicks, types, presses keys, screenshots its window and quits without saving; the agent asks per app in the chat (this feature, always in this repository, or no), and Repository setup lists the apps allowed always | 64 · Cloud and computer use | prototype (osascript/JavaScript for Automation and `screencapture`; the permission card, steps and evidence work end to end; not verified on a real app beyond one short TextEdit run (open, new document, type, screenshot, quit without saving); a locked Mac is reported as "The Mac is locked") | v0.4 |
| QA-12 | Each computer-use action is a run step with its window screenshot: a card in the chat ("Used TextEdit · computer use · 4 actions · 7s"), a replay page by page with ← →, kept as map-run evidence (QA-6) | 64 · Cloud and computer use | built | v0.4 |
| QA-13 | Computer-use steps in journeys: a journey command that calls `threadline-computer` writes each action, named with `--step`, as a step of the run's `manifest.json` with its screenshot | 64 · Cloud and computer use | built (a starter `threadline/journeys/macos.sh` is offered in Repository setup when the repository builds a macOS app: an Xcode project for `macosx` or a Swift package with a macOS executable; each screen runs `threadline/journeys/macos/<screen>.sh`, or opens the app and takes one screenshot) | v0.4 |
| QA-8 | Watch a run live in a right panel (screen image refreshed under a second, steps ticking off), replay the recording afterwards, page through steps full size with ← → | 8 · Feature map | built (`current`, `pending`, `live`, `video` and `stream` in `manifest.json`; an MJPEG `stream` on this Mac plays smoothly (30 fps measured in the harness) and `threadline live -- <command>` serves JPEG frames a command writes, e.g. `idb video-stream --format mjpeg`; frames fade over each other, so nothing blanks between steps or screens; opens by itself for runs started anywhere — the app, Run all, auto-runs, the CLI, automations, bots — and follows Run all's queue with Stay on this screen. a run whose manifest names its device (`device`, or a UDID in `live` or `target`) gets real video by itself: the background service captures a booted iOS simulator with `idb video-stream --format h264` (an Android device with `adb exec-out screenrecord`), one capture per device shared by viewers and back-to-back runs, and the panel decodes it with WebCodecs; 27–28 fps measured on a real iPhone 17 Pro simulator; falls back to `live` when idb is missing or the webview can't decode H.264; a decoder error waits for the next key frame instead of falling back, and the fallback fades from the last video picture. With ffmpeg, iOS video comes from idb's raw frames encoded with VideoToolbox: no smearing, a key frame a second, 10 even pictures a second (more makes idb's raw relay fall behind); without it, idb's own H.264, which smears after motion until its next key frame (6–10 s). Get ready installs ffmpeg for simulator runs when installing without asking is on. Not verified: the panel in the real Tauri window Not verified: a real Android device, only unit-tested) | v0.2.1 |

## CLD · Cloud workspaces

A feature can run on a machine elsewhere, made with the person's own account and CLI. Threadline never hosts it.

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| CLD-1 | Workspace provider port with Docker (a container on this Mac, from the dev container image or `node:22-alpine`), the remote hosts added under Remote hosts (a folder in the host's home over `ssh`), GitHub Codespaces (`gh codespace`), Fly.io, Daytona and E2B; each says whether it's ready and the command that fixes it (install, sign in, the `codespace` scope) | 64 · Cloud and computer use | built (Docker tried end to end; each readiness check gives up after a few seconds and a stopped Docker Desktop says so with `open -a Docker`; Codespaces detects sign-in and scope, creating one is not tried because it bills; SSH hosts, Fly.io, Daytona and E2B drive their CLIs as documented and are marked "Not tried yet") | v0.4 |
| CLD-2 | Start a feature on a cloud machine from **Cloud** at the top of a feature: This Mac or a provider, machine and cost per hour, stop when idle for 10 min, 20 min or 1 h | 64 · Cloud and computer use | built | v0.4 |
| CLD-3 | The agent runs on the machine: the feature folder goes up as a git bundle before each message (only what changed after the first), the agent CLI runs there with its output streamed back into the chat, and what it changed comes back into the feature folder when the run ends; open a shell there, or install the agent CLI there | 64 · Cloud and computer use | built (the agent signs in on the machine with `ANTHROPIC_API_KEY`/`OPENAI_API_KEY` passed through, or in its shell; computer use and your MCP servers stay on this Mac) | v0.4 |
| CLD-4 | While it runs: "Running in the cloud · Docker · up 38 min · $0.11 so far", stop and start again, stopped by itself after the idle time, **Bring it to this Mac** brings the last changes back and deletes the machine | 64 · Cloud and computer use | built | v0.4 |

## SH · Ship

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| SH-1 | Trace timeline linking spec, design, build and QA | 6 · Ship | built | v0.1 |
| SH-2 | Ready-to-merge checklist | 6 · Ship | built | v0.1 |
| SH-3 | Merge into main from the app | 6 · Ship | built (local merge, no push; or merge the pull request on GitHub with squash, merge commit or rebase, remembered per repository) | v0.1 |
| SH-4 | Release note drafted from the thread | 6 · Ship | built (spec summary, decisions, done-when and checks of each feature shipped since the last release; editable before and after) | v0.3 |
| SH-5 | AI-drafted commit and PR text, open the PR on GitHub | 24 · Open PR | built (drafted from the agent summary, done-when progress, decisions and checks; editable) | v0.1 |
| SH-6 | Failing CI checks and PR review comments go back to the agent | 25 · PR checks | built (failing checks and review comments in one message; ship again pushes to the same PR) | v0.1 |
| SH-7 | Finish the pull request in the app: draft → ready, merge, auto-merge when checks pass; shipped when the host reports it merged | 25 · PR checks | built (the daemon polls open pull requests: 30 s while checks run, 2 min otherwise, backing off to 15 min on errors; on every host in INT-3) | v0.4 |
| SH-8 | Stacked pull requests: start a feature on top of another feature's branch; its pull request goes into that branch; when the one below merges, it moves onto main (its own commits replayed, force-pushed with lease, pull request retargeted); the stack shows in the feature list and on the Ship step | 47 · Finish the pull request | built (each open pull request in the stack shows draft, auto-merge and checks from the host's last answer; a replay that conflicts is left for Update from main) | v0.4 |
| SH-9 | Pull request comments in the app: review threads with file and line, reply, comment, resolve and reopen, reactions as icons, one thread to the agent | 56 · Integrations and PR comments | built (Draft a reply: a read-only agent run drafts a reply you edit before sending; Bitbucket has no reactions and Gitea can't resolve, because their APIs don't) | v0.4 |

## IA · One tree

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| IA-1 | One tree across the app, Area → Screen → Feature, taken from the map: features filed by the screens their spec names, then the screens their changes touch; designs under their feature's screen; docs by kind (Product, Design, Engineering, Changelog) and by screen; the same left tree and filters (feature, status, date) in Designs, Docs and screen pages; a screen page with its screenshot, design history, features, journeys, decisions and docs; Unsorted with **File under…**, saved in `threadline/config.json` | 31 · Designs, 18 · Docs | built (each screen shows its count, empty ones dimmed, with **Hide empty screens**; a screen or filter that leaves nothing says so with **Show all**, **File … here** or **Clear filters**; runs and screenshots come from the map; the living map's new screens get no filing suggestion yet) | v0.4 |

## MAP · Feature map

The map of the user's own app: every screen, how to reach it, and what "working" means there. QA and smoke runs drive it; shipped features update it.

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| MAP-1 | Map of screens grouped by area, with health per screen | 8 · Feature map | built | v0.1 |
| MAP-2 | Journeys per screen: get there, steps, pass when, watch out | 8 · Feature map | built | v0.1 |
| MAP-3 | Draft the map from routes and tests | 8 · Feature map | built (Next.js app and pages routers, React Router and Vue Router paths, Expo Router files, root HTML pages; test names become journeys) | v0.1 |
| MAP-4 | Show which features changed a screen | 8 · Feature map | built | v0.1 |
| MAP-5 | Run a screen's journeys, or all of them | 8 · Feature map | built (**Run** per screen; **Run all**, **Run failing** and **Run out-of-date** in the Map header, ⌘K and `threadline map run --all [--failing\|--out-of-date] [--wait]` run the screens one after another in the repository's run queue (MAP-7) with progress and Stop in the header and a summary linking each failing run; running screens show their step on the row whoever started them; results kept as runs, QA-6) | v0.1 |
| MAP-6 | Latest screenshot on map cards | 8 · Feature map | built | v0.2 |
| MAP-8 | What a run needs on this Mac: a card that names the blocker (Docker off or missing, simulator off, idb helper stopped, Android emulator off, a CLI missing, a port taken), shows the fix, runs it only on a click, shows progress and runs the step again; journey commands can report `needs` in `manifest.json` | 8 · Feature map | built (on map runs, the run panel, Checks, the preview and the cloud picker; a harness fix given only in part, like `ctl.mjs … down`, is completed from the journey command into **Fix it and run again**, else shown without a command; the Android emulator card needs an AVD to start and isn't covered by a journey) | v0.4 |
| MAP-9 | The map follows the code: when commits land on the main checkout's branch (checked every 15 s and when the Map opens) or a feature's pull request merges, screens are drafted again and merged into the saved map; new routes become **New** screens, removed routes are flagged **Route gone** (keep or remove), screens whose files changed are **Out of date** with the commits or features that changed them until a run passes; a "Map updated · N changes" note to review and undo; a repository setting, on by default | 65–70 · Living app map | built (routes come from the existing drafter, so only the routers MAP-3 reads; the first look only records where the code is; the out-of-date marks and update history live on this Mac, the map and changelog in the repository) | v0.4 |
| MAP-10 | Journeys repair themselves: **Update journey** on a failing out-of-date screen starts the repository's agent in a new feature with the failing steps and output, the diff since the journey last passed and the journey, runs the journey again in that feature's folder and shows whether the fix passes or needs review; **Fix broken journeys on their own** starts it by itself (off by default) | 69 · How it stays fresh | built (the fix stays in its feature until you ship it; the diff comes from the commits that marked the screen out of date, so a screen marked only by a merged pull request gets the feature's title without a diff) | v0.4 |
| MAP-11 | Runs check the code first: before **Run** or **Run all** on the Map, the repository's checkout is compared with its upstream (or `origin/<default>` when on the default branch or detached) after a quiet fetch that gives up after 8 s; behind, a card says "The code here is N commits behind origin/main" with **Update to latest** (fast-forward, or a detached checkout of the upstream) and **Run anyway**; a tree with uncommitted changes is never touched | 8 · Feature map | built (the check is on the Map's buttons and ⌘K; runs from the CLI, automations and bots aren't asked; a failed check never blocks a run) | v0.4 |
| MAP-12 | A screen whose journey command names a missing journey file shows **No journey** instead of failing, and Run all counts it skipped | 8 · Feature map | built (a run with no steps whose output says a module, script or file isn't there) | v0.4 |
| MAP-13 | The Map as a grid of screen cards by area: the latest screenshot, a health dot and a short state (`3/3`, **Out of date**, **New**, **No journey**, **Route gone**), the features that changed it; a card opens the screen's journeys, runs and features; **Grid** / **List** toggle kept per Mac | 8 · Feature map | built (screens with no run show a placeholder; Run and Watch appear on the card on hover or focus) | v0.4 |
| MAP-14 | The map linked to the feature: **Screens it changes** on a feature (its files, journeys it adds or changes in its copy of `threadline/map.json`, screens it adds) with before (the repository's newest run) and after (the feature's newest run) screenshots and each added or updated journey with its latest result; **Features that changed it** on a screen with each feature's newest run there; feature screen checks run the feature's version of the journeys | 8 · Feature map | built (before/after compare runs, not designs against the running app; mounted in Build progress and the spec rail, and `entities/map` exports `FeatureScreensPanel` and `ScreenFeatures` for other views) | v0.4 |
| MAP-15 | Get ready before runs: before **Run**, **Run all**, **Run failing**, **Run out-of-date** and a feature's screen checks, one **Get ready** panel lists everything the runs need (what the feature-qa harness reports with `ctl.mjs … ready --json`, programs the journey commands start, what the last failure pointed at, missing project packages) with each one's status; helpers the run owns start by themselves, starting Docker Desktop, installing a tool or stopping a program asks once (**Start and run**), each item is waited for with its own limit and live progress, failed starts are tried again with backoff, and the runs start only when everything is ready; during Run all a failure caused by the Mac pauses the batch, gets the Mac ready, runs that screen again and goes on, and a screen the Mac keeps blocking counts **Blocked by the Mac**, not failed; a port held by another program is named with its folder, and another checkout of the same project can be stopped; a per-repository setting **Fix the Mac without asking** (on by default) starts Docker Desktop, restarts helpers and stops this project's server in another checkout with no prompt, showing progress and a log (**Done so far**, then **Fixed on the Mac** on the map), while installing asks unless **Install missing tools without asking** is on (off by default) and another project's program is never stopped; **Don’t ask again** on the panel turns the setting on; with it on, a single **Run** or a queued run that a dead helper or harness service stops gets the Mac ready and runs again by itself | 8 · Feature map | built (harness readiness comes from feature-qa's `ctl.mjs`; other journey commands get the Mac probes, their programs and their last failure; with the setting off a single **Run** that fails on the Mac shows the MAP-8 cards; auto-runs after an agent's build are not recovered; the QA harness itself is not installed for you, only named when missing) | v0.4 |
| MAP-16 | A bigger device in the run panel: a handle between the device and the steps to drag its height, quick sizes S / M / L / Fit remembered per repository, **Focus** (F) that fills the panel's height with the steps folded into a rail, and **Pop out** (O) that shows it as large as the window allows with the live step under it; the device keeps its shape at every size, for simulator video, screenshots and web previews | 8 · Feature map | built (sizes are kept in this Mac's app storage, not synced; F and O are fixed keys, listed in the shortcuts dialog but not changeable) | v0.4 |
| MAP-18 | Runs test the latest code: before runs, with **Fix the Mac without asking** on, a clean checkout that is behind moves to the latest upstream (fast-forward, or a detached checkout) with no card and a **Fixed on the Mac** note; harness services started from an older commit whose code changed are reported stale by `ctl.mjs … ready --json` and restarted (Metro with a cleared cache); a dev build installed before native files changed is rebuilt and reinstalled with `ctl.mjs … build`, its commit recorded; the run panel and the Run all summary show the commit tested (“Tested 4e6671c · #215 …”) | 8 · Feature map | built (the checkout catches up from the Map's buttons only, not from the CLI, automations or auto-runs; a service the harness didn't start is judged by its start time; database containers aren't restarted, the server's migrations run when it restarts) | v0.4 |
| MAP-17 | Run storage: recordings are kept only for each screen's newest runs (2 by default), its newest failure and runs a person kept with **Keep this run**; older runs keep their screenshots and steps but lose their video, and leftover recordings like `raw.mp4` go once the run ends; a per-repository size limit (1 GB by default) deletes the oldest videos first, then the oldest runs, never a screen's newest pass or failure; cleanup runs after each run and when the repository opens; Settings → **Run storage** shows total, video size and run count with **Clean up now** and both settings; the Runs tab shows the size in one line | 8 · Feature map | built (sizes count `.threadline/runs` only; folders without a run record are counted but never deleted) | v0.4 |
| MAP-7 | Auto-runs: after the agent builds a feature, run the journeys of the screens it changed before ship; off by default, one queue per repository, a failure warns and doesn't block | 8 · Feature map | built (Repository setup switch; queue shown on the map and the Checks step, where a waiting run can be removed and the running one stopped) | v0.2.1 |

## PT · Prototypes

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| PT-1 | Click-through prototype from each screen's last passing run: steps as clickable frames (click anywhere or the hotspot, back, jump between screens and journeys), viewed in the app and exported as one HTML file with the images inside | 8 · Feature map | built (hotspots only where the journey command reports them) | v0.3 |
| PT-2 | Screens linked by the journeys' navigation: a step whose next step reports another screen's `route` links the two, the hotspot opens that screen, and **Leads to** / **Reached from** list the links, in the app and the exported HTML | 65–66 · Living app map | built (links only where journey commands report `route` per step; each screen still shows its last passing run, recaptured on every run) | v0.4 |

## DP · Releases

Threadline runs the user's own deploy commands. It never hosts the app.

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| DP-1 | Environments: preview per branch, staging, production | 9 · Releases | built (deploy command, URL and health check per environment in `threadline/config.json`, set in Repository setup) | v0.3 |
| DP-2 | Release pipeline: build, deploy, smoke run, promote | 9 · Releases | built (a daemon job per release with step logs and cancel; one release runs at a time) | v0.3 |
| DP-3 | Smoke run on each environment using feature-map journeys | 9 · Releases | built (journey commands with `THREADLINE_BASE_URL`; evidence kept as map runs) | v0.3 |
| DP-4 | Promote to production with approval | 9 · Releases | built (one confirmation; no approval by other people yet) | v0.3 |
| DP-5 | Release history and roll back | 9 · Releases | built (rollback reruns build and the production deploy for the earlier commit and is kept as a release) | v0.3 |

## FI · Files

The feature's own folder, browsed and edited next to the chat (**Files** at the top right of a feature).

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| FI-1 | Explorer of the feature folder: respects .gitignore, natural order, changed-file badges, "Changed" list; create, rename, move and delete files and folders | 53 · Files | built (falls back to the repository, read-only, before the feature has a folder; drag rows onto a folder to move them, drop files from Finder to copy them in; a delete can be undone for 10 s and stays in Recently deleted for an hour) | v0.2.1 |
| FI-2 | Quick open (⌘P) with fuzzy search, `path:line` and `:line` | 53 · Files | built (index and ranking in the daemon behind `files.search`, also for `@` file mentions; 50,000 paths ranked in well under 0.2 s) | v0.2.1 |
| FI-3 | Code editor (CodeMirror 6): highlighting for common languages, ⌘S save, conflict when the agent changed the file meanwhile | 53 · Files | built (keep mine or use theirs; files over 1 MB open read-only and only the first 4 MB is shown; each open tab keeps its undo history while the app runs) | v0.2.1 |
| FI-4 | Add a file or selected lines to the chat | 53 · Files | built (the chip sends the path and up to 6,000 characters of the selection) | v0.2.1 |
| FI-5 | Viewers: images, PDF, Markdown (the Docs renderer), Mermaid, CSV/TSV tables | 53 · Files | built (Markdown, Mermaid and CSV switch to Source to edit; tables show 500 rows at a time; changed images compare with the feature's starting point side by side or with a swipe; diagrams pan and zoom) | v0.2.1 |

## DC · Docs

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| DC-1 | Docs as Markdown in the repo, browsable in the app | 18 · Docs | built (README files, root Markdown and docs/**; tree, rendered view with tables, code, links between docs and relative images, search over titles and text; respects the app folder and paths to leave out. code blocks coloured for 16 common languages; raw HTML shows only its text and images) | later |
| DC-2 | Doc changes drafted from merged features, shown inline | 18 · Docs | built (a read-only agent round drafts doc edits for a shipped feature: by hand from the Docs screen, or after every ship when "Draft doc changes after each ship" is on in Repository setup (off by default); edits show block by block as added and removed on the doc; Draft again and Stop) | later |
| DC-3 | Accept or edit pending doc changes | 18 · Docs | built (accept or edit writes the doc into an "Update docs for FEAT-n" feature that ships like any other; dismiss with 10 s undo; a doc that changed since the draft must be drafted again) | later |
| DC-4 | Docs pile up: shipping a feature writes `docs/features/FEAT-n.md` (or a set folder) into its commit with what changed, files, screens, decisions and journeys, keeping text around its markers; map updates go to `threadline/map-changelog.md`; a repository setting, on by default | 18 · Docs | built (no agent run: the doc is assembled from the thread, the spec and the map) | v0.4 |

## APP · App-wide

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| APP-1 | Design foundations: colors, type, thread states, components | Foundations | built ([DESIGN.md](DESIGN.md)) | v0.1 |
| APP-2 | Dark mode | 10 · Settings, 11 · Build dark | built (system, light or dark from ⌘K; more themes in APP-20) | v0.1 |
| APP-3 | Inbox: questions, approvals and failures waiting on you | 16 · Inbox | built (top of the Features screen) | v0.1 |
| APP-4 | Agents: running and past runs, pause reasons, stop | 17 · Agents | built (running now with stop, recent runs with duration, cost and result) | v0.1 |
| APP-5 | Settings: agents, who does what, agent permissions | 10 · Settings | built (theme, notifications, default command permission; team defaults in Repository setup) | v0.1 |
| APP-7 | Restore windows, chats and tabs after restart | 20 · Notifications | built (last screen per repository, last tab per feature, chat and spec drafts) | v0.1 |
| APP-8 | Notifications: agent done or needs you; Dock badge, sound, mute per feature | 20 · Notifications, 28 · Settings app | built (notify when away, sound, mute per feature, Dock badge; also when the agent asks or is refused a command mid-run, CI fails on a pull request, or it's merged or closed; inbox rows can be marked unread. Permission requests come from Claude Code; Codex runs don't report them) | v0.1 |
| APP-9 | Command palette and quick jump (⌘K) | 19 · Palette | built (shows the current keys; ⌘J jumps to a feature) | v0.1 |
| APP-14 | Keyboard shortcuts: every command with its keys, remap with conflict check, reset; stored in app data | 55 · Shortcuts and commit | built (Default, VS Code and Vim presets; keys inside text fields such as Enter, and the terminal's own keys, stay fixed) | v0.4 |
| APP-11 | Keep the Mac awake: always, while agents work, or off | 28 · Settings app | built (`caffeinate -i -s` held by the background service; sidebar shows when it's on) | v0.1 |
| APP-12 | Agent tools: your MCP servers and skills reach Claude Code runs; refused tool calls shown in the chat with allow once / always | 28 · Settings app | built (Codex: network refusals use the same card, and Settings says Codex uses ~/.codex as is; its other sandbox refusals never reach `exec --json`. Claude Code: allow one tool, all of one server's tools (`mcp__<server>__*`) from the chat or Settings, or every server in ~/.claude.json up front; Settings lists MCP servers and skills read from your files rather than from a live run; plugin skills and servers only with Everything) | v0.1 |
| APP-10 | Rate limits and reset time per agent account | 17 · Agents | built (5-hour and weekly limits with reset times from each agent's account, refreshed every 5 minutes and after runs; per-model weekly limits for Claude Code; a run stopped by a limit (build, design, spec review, spec question, spec check) goes on after the reset. Not yet: Claude Code's statusline feed) | v0.1 |
| APP-13 | Several accounts per agent: add one with a guided sign-in, plan and limits per account, pick one per feature or by default, switch accounts automatically when a run hits its limit | 39 · Accounts | built (Claude Code through its own `CLAUDE_CONFIG_DIR` per account, Codex through `CODEX_HOME`; sign-in runs `claude auth login` / `codex login` in that folder in a terminal inside Settings, with Terminal.app as a fallback; the session moves with the switch (Claude Code transcript, Codex rollout file), and a moved session the service refuses starts over with a written handoff; paused runs go on with whichever account is ready first. Not yet: MCP servers from `~/.claude.json` when agent tools are set to Everything on an added Claude Code account) | v0.1 |
| APP-15 | Automations: prompts on a schedule, on a push or when a pull request opens, per repository; each run a new feature that can run checks and open a draft PR; run history, pause, run now, missed-run and near-limit choices, agents-at-once cap; background service at login | 57 · Automations | built (presets and cron in this Mac's time zone; push and pull request triggers poll the remote once a minute (no webhooks) and skip Threadline's own `thread/` branches; a branch filter picks the branch to start from, to watch, or pull requests into; list committed in threadline/config.json, on/off and history per Mac; Settings → This Mac adds a LaunchAgent that starts the background service at login) | v0.4 |
| APP-18 | More agents through the generic driver: presets for Gemini CLI, OpenCode, Aider, Cursor Agent, Amp, Qwen Code, Goose, Copilot CLI and Crush; install hints; "Add a custom agent" with Try it on a sample | 61 · Plugins and more agents | built (presets and custom entries are YAML read by one driver; every preset passes the contract suite against its stream: OpenCode recorded from a real run, the others built from their documented output; a real OpenCode build verified in the app. models in the picker from the CLI's own list (OpenCode, Cursor Agent) or the preset's aliases; messages mid-run for JSON-input (Amp) and typed agents. Not yet for these agents: plan limits, accounts) | v0.2 |
| APP-19 | Agent CLI updates: installed against newest version for each agent, Update runs the right command | 61 · Plugins and more agents | built (newest from npm, GitHub releases or Homebrew, kept for an hour; brew upgrade, npm install -g or the agent's own updater, chosen from where the binary lives) | v0.2 |
| APP-20 | Themes beyond light and dark: built-in themes, import a theme JSON or a VS Code color theme, with a contrast check | 61 · Plugins and more agents | built (Solarized light and dark, high contrast; imported themes preview live with six contrast pairs and stay on this Mac) | v0.2 |
| APP-21 | Plugins: a manifest with permissions, Settings to add, switch on and off and remove; plugins run as child processes on the daemon's RPC with a scoped token and add ⌘K commands and a sidebar panel drawn from declarative JSON | 61 · Plugins and more agents | built ([plugins.md](plugins.md); example plugin Feature pulse. Permissions shape the API a plugin gets, not an OS sandbox. Not yet: a plugin directory, events beyond its own commands) | v0.2 |
| APP-22 | Resources: CPU and memory of every agent run, agent terminal, terminal, preview server, command, journey run and the background service, by feature; this Mac's CPU, memory and free disk; feature folder sizes with Remove; a sidebar reading that warns when memory runs short | 59 · Resources | built (sampled with `ps` every 2 s while the screen is open and every 15 s otherwise; memory pressure from `kern.memorystatus_vm_pressure_level`; folder sizes with `du`, measured again after 5 minutes; macOS only; lists what runs on this Mac, so repositories on SSH hosts are left out and each host's background service hibernates its own previews and terminals) | v0.4 |
| APP-23 | Hibernate idle features: preview servers and agent terminals idle for 15 min, 30 min (default) or 1 h stop, keeping their sessions; opening them wakes them (`claude --resume`, `codex resume`); never while the feature's agent works | 59 · Resources | built (a preview counts as idle when the feature's preview, chat or terminal hasn't been open for that long; an agent terminal when nothing was typed or shown; shell terminals never hibernate; what is hibernated, with each agent terminal's session, is kept in the repository's app data and still shows (and wakes) after the background service restarts) | v0.4 |
| APP-6 | Paid team features: sync, shared workspaces, SSO (separate private code) | — | later | later |

## CLI · Command line and orchestration

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| CLI-1 | `threadline` command on the same socket as the app: status, features list/new/show, spec approve, run (send a message), stop, checks run, ship, map run (one screen or `--all`), live (serve a run's screen as a stream), folder and diff, terminals list/open/read/send, wait for an agent's state, a feature's checks or a map screen's journeys; `--json` on every command; starts the background service when it isn't running | 54 · CLI | built | v0.4 |
| CLI-2 | Install command-line tool from Settings: a link in /usr/local/bin, or ~/.local/bin when that isn't writable; remove it again | 54 · CLI | built (says when the folder isn't on the PATH; the app bundle ships the command next to the background service) | v0.4 |
| CLI-3 | Agents in Threadline runs get the command on their PATH, their feature and repository in the environment, and a short guide (`threadline guide`) pointed to from the first prompt of each session | 54 · CLI | built (Claude Code may run `threadline` without asking; Codex reaches the app only when its sandbox allows the network) | v0.4 |
| CLI-4 | Worker features: an agent (or you) starts workers for parts of a feature with `feature new --parent FEAT-n --agent claude\|codex --prompt …`; each gets its own folder and branch from its lead's branch; workers can start workers, 3 levels deep; `--after FEAT-a,FEAT-b` starts one once those are done (and drops it if one fails); at most 3 agents (Settings → This Mac → Agents at once) work at once per repository and later workers wait for a slot; `wait` returns when they settle or one asks; `ask` waits for an answer from the lead or you, `reply` answers; `note` writes to the lead's log; `diff` gives a worker's changes as a patch for the lead to apply | 54 · CLI | built (the limit counts agent runs in one repository and holds back only workers, not runs you start) | v0.4 |
| CLI-5 | Workers view: the lead and every worker under it as a tree of cards with agent, state, what a waiting worker waits for, last reply or question and changed files; answer a waiting worker in place; the lead's log; Stop all (also calls off waiting workers); reached from **Workers · N** at the top of a lead and **Lead FEAT-n** on a worker | 54 · CLI | built | v0.4 |

## INT · Integrations

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| INT-1 | GitHub: start from an issue, link PRs and checks | 26 · Issue picker | built (pick an open issue; the spec links back and the pull request closes it) | v0.1 |
| INT-2 | Linear and Jira issues | 26 · Issue picker | built (Linear API key or Jira site, email and token, kept in the keychain; issues assigned to you) | v0.1 |
| INT-3 | More git hosts behind the pull request port: GitLab (merge requests), Bitbucket Cloud, Azure DevOps, Gitea and Forgejo; open, checks, merge, auto-merge, comments; picked from the origin remote, tokens in the keychain, set in Settings → Git hosts | 56 · Integrations and PR comments | built (GitHub and Gitea run end to end against real servers; GitLab, Bitbucket and Azure DevOps pass the same contract suite on recorded answers but haven't met a live server; Bitbucket Data Center and Azure DevOps Server aren't covered; GitLab goes through its REST API, not `glab`) | v0.4 |
| INT-4 | Slack bot over Socket Mode: your own Slack app from a manifest, tokens in the keychain; mention it or DM it to start a feature, replies in the thread with the agent's questions as buttons, approve and build, open the pull request, checks and merge | 62 · Bots | built (checked against a stand-in Slack server; not yet against a real workspace) | v0.4 |
| INT-5 | GitHub bot: comment `@threadline …` on an issue or pull request in the bot's repositories; read through `gh` every 15 s, replies as comments | 62 · Bots | built (a comment on a pull request builds on top of its branch and opens its pull request into it; pull requests from forks start from the default branch) | v0.4 |
| INT-6 | Linear bot: comment `@threadline …` on an issue; read through the Linear API every 20 s with the key from Settings → Issues, replies in the comment's thread | 62 · Bots | built (checked against a stand-in Linear server; replies are posted as the key's owner) | v0.4 |
| INT-7 | Bot permissions and activity: repositories, who may ask, read only or build and ship, channels or teams per bot; ask before an agent starts, agent, an off switch and an activity log for all; replies in English or Korean per bot | 62 · Bots | built | v0.4 |

## MOB · Phone companion

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| MOB-1 | Pair a phone from Settings with a QR code: one-time code (10 minutes, one phone, 5 tries) for a long-lived device token, list and unpair phones | 63 · Mobile | built (token kept as SHA-256 only; unpairing ends the phone's open connection at once) | v0.4 |
| MOB-2 | HTTPS on the local network with this Mac's own certificate authority, installed on the phone at pairing; Tailscale as an opt-in way in, no hosted relay | 63 · Mobile | built (P-256 CA limited by name constraints to local and private-network names, fingerprint shown on both sides; plain http only hands out the certificate; Tailscale detected with its tailnet name and a `tailscale serve` command; public addresses refused) | v0.4 |
| MOB-3 | Phone app (PWA served by the background service): features with their state, inbox, agents working now with stop, settings | 63 · Mobile | built (live through an event stream; light and dark; follows the phone's language: status lines and notifications come from the daemon as codes the phone writes itself, and errors are written in the phone's language) | v0.4 |
| MOB-4 | A feature's chat on the phone: read, reply, answer questions, allow a refused command, approve the spec, stop; the spec | 63 · Mobile | built (same handler and command permission as the Mac; repositories on remote hosts go through the same SSH link as the Mac's window; files, terminals, accounts and settings stay off the phone) | v0.4 |
| MOB-5 | Notifications on the phone through Web Push, with keys made on the Mac | 63 · Mobile | built (VAPID and aes128gcm in the background service; same moments, switch and mutes as the Mac, automation runs included; verified with Chrome, iPhone needs the Home Screen app — not tried on a real iPhone) | v0.4 |
| MOB-6 | Screen checks and their runs on the phone, step by step with screenshots | 63 · Mobile | built | v0.4 |

## OPS · Running the open-source project

| ID | Feature | Board | Status | Release |
|---|---|---|---|---|
| OPS-1 | Hand-started release workflow: channel, version guard, tag, per-OS builds | [releasing.md](releasing.md) | prototype (manual workflow with version and channel inputs, Apple silicon and Intel builds, signed update files, a draft release; publishing it refreshes the channel manifests) | v0.1 |
| OPS-2 | macOS signing and notarization; Windows signing (SignPath) | [releasing.md](releasing.md) | prepared (signs and notarizes when the Apple secrets are set; needs an Apple Developer account) | v0.1 |
| OPS-3 | Auto-update with visible Stable and Beta channels | [releasing.md](releasing.md) | built (Settings → Updates: Automatically / Ask first / Off and Stable / Beta; waits for agent and journey runs; restarts the app and the background service; source builds update from their checkout's main) | v0.1 |
| OPS-4 | Opt-in telemetry, "never sent" list, DO_NOT_TRACK | 28 · Settings app | built (no telemetry at all; Settings → Privacy says so) | v0.1 |
| OPS-5 | Crash and hang capture with opt-in scrubbed upload | 28 · Settings app | built (daemon and app-shell panics, window errors, and freezes of 5 s or more caught by a shell-side heartbeat watchdog (also when they never recover) kept in logs/crashes; Settings → Privacy lists them with what each contains and what was removed; Report opens a prefilled GitHub issue; off under DO_NOT_TRACK) | v0.1 |
| OPS-6 | Issue templates, SECURITY.md, CONTRIBUTING, Dependabot | [operations.md](operations.md) | built | v0.1 |
| OPS-7 | Homebrew cask and beta cask, bumped by CI | [releasing.md](releasing.md) | built (`threadline` and `threadline@beta` casks in GangEunzzang/homebrew-tap; its workflow moves them to the newest stable and newest release every 6 hours and audits them) | v0.1 |
| OPS-8 | Docs site with a "first feature in 10 minutes" page | 29 · Docs website | built (apps/docs builds docs/*.md into a static site; .github/workflows/docs.yml publishes it to GitHub Pages once Pages is set to GitHub Actions) | v0.1 |
| OPS-9 | Curated CHANGELOG.md | [operations.md](operations.md) | built | v0.1 |

Benchmark notes: [benchmark-orca.md](benchmark-orca.md)
