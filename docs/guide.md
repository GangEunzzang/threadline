# Threadline user guide

Threadline keeps one thread per feature, from the first sentence you write to the merged code. AI coding agents you already use (Claude Code or Codex) do the work. You decide what gets built and what ships.

New here? [Your first feature in 10 minutes](first-feature.md) walks one small change from a sentence to merged code.

- [Install](#install)
- [Your first five minutes](#your-first-five-minutes)
- [How a feature moves](#how-a-feature-moves)
- [Repository setup](#repository-setup)
- [What Threadline writes to your repository](#what-threadline-writes-to-your-repository)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Troubleshooting](#troubleshooting)

## Install

You need:

- macOS 12 or later
- git
- At least one agent CLI, installed and signed in once from a terminal:
  - [Claude Code](https://docs.claude.com/en/docs/claude-code): `claude`
  - [Codex](https://github.com/openai/codex): `codex`
- Optional: the [GitHub CLI](https://cli.github.com) (`gh auth login`), to open pull requests from Threadline

Build and install the app from source:

```sh
pnpm install
pnpm app:install   # builds Threadline.app into ~/Applications
```

Open **Threadline** from Applications or Spotlight. If your repositories are under Desktop or Documents, macOS asks once whether Threadline may open that folder; the build is signed with a certificate made on your Mac, so rebuilds and updates from source keep your answer.

## Your first five minutes

The fastest way to learn Threadline is the sample project.

1. On the welcome screen, choose **Try it with a sample project**.
   - Threadline makes a tiny todo app in its own folder, so nothing touches your code.
   - It opens a feature that is ready to go.
2. The **Getting started** panel on the right tracks where you are. **Show me where** jumps to the right tab.
3. Follow the five steps below once. Then open your own repository with **⌘O**. A folder that isn't a git repository yet, or one with no commits, gets **Make it a git repository**: it runs `git init` when needed and commits what's there as the first commit.

## How a feature moves

Every feature has five stages. They show as dots at the top of the feature and in the feature list:

- **Orange** means it needs you.
- **Blue** means an agent is working.
- **Green** means the stage is done.

| Stage | What happens | Where |
|---|---|---|
| **1. Spec** | You describe the feature. Edit the text until it says what "done" means, then **Approve**. Nothing is built before that. | Spec tab |
| **2. Design** | Optional. **Draft 3 designs** has the agent read your design system and write 3 different options as HTML files. Open one to see it full size and **Approve** it, or describe changes in the chat for another round. The approved design goes to the agent when it builds. **Skip design** (or just asking the agent to build) skips it. | Design tab In a repository with backend code and no screens, approving a spec that names no screens skips this step by itself. |
| **3. Build** | **Start building** on the Next step card sends "Build it as the spec says." with the agent and model picked in the chat, or tell the agent what to build in the chat on the left. It works in its own folder on its own branch (`thread/feat-n-…`) and you can keep talking to it. Each changed file and its diff shows up as it finishes. | Chat, Changes tab |
| **4. QA** | Run your checks (tests, lint, build) on the feature's branch. If they fail, **Ask the agent to fix it** sends the command and its output back to the agent. Checked by hand? **Mark as verified**. | Checks tab |
| **5. Ship** | **Merge into main** commits the work and merges it on your machine (nothing is pushed). **Open pull request** pushes the branch and opens a PR with the spec as its description; the feature counts as shipped once GitHub merges it. | Ship tab |

If the agent changes the code after QA or Ship, those stages open up again, so you never ship something you didn't check.

The **Next step** card at the top of a feature always holds the one thing to do now: answer the agent's questions, draft the spec, approve it, start building, run the checks (it runs the suggested command at once), ship, or start the next feature once this one shipped. **⌘⇧Enter** does it from anywhere in the feature, also while Preview, Files or Terminal is open, and ⌘K lists it first as **Next step: …**.

The checks command is, in order: `checks` in `threadline/config.json`, the command last run on a feature in this repository, then a guess from the project (`npm test`, `cargo test`, …), also inside the app folder set in Repository setup (`cd mobile && npm test`).

### Where a feature starts

- A new feature folder starts from the latest `origin/main` (or whatever the remote's default branch is). Threadline fetches it first, so a main checkout you haven't pulled in a while doesn't matter. Without a remote, it starts from the branch your main checkout is on.
- **Branch from** on the New feature screen picks another starting point: a local branch, or a branch on origin (handy for stacking work on a pull request still in review). A pull request for that feature goes into the branch it started from. **A commit…** takes a commit SHA instead (Threadline fetches first and checks the commit exists); such a feature follows the default branch afterwards.
- **Branch from → On top of a feature** stacks the new feature on another feature's branch, so you can keep going while that one is in review. Threadline commits what the other feature's agent left first. The new feature's pull request goes into the other feature's branch (its branch is pushed too), and merging it on this machine waits until the one below lands. The feature list marks it **on FEAT-21**.
- When the feature below merges, the ones on top move by themselves: their own commits are replayed onto main and pushed (with anything the agent did since the last push), and their pull requests are pointed at main, so their checks run again. If the replay conflicts, nothing changes and **Update** takes it from there.
- When the starting branch moves on, the feature shows **N commits behind main · Update**. **Update** commits the work so far and merges main into the feature's branch. If files conflict, nothing changes: the merge is undone, the files are listed, and **Send to the agent** asks the agent to do the merge and resolve them.

### Talking to the agent

- **Enter** sends. **Shift+Enter** adds a new line.
- Later messages continue the same session, so the agent remembers what it did. This works for Claude Code and Codex.
- You can switch the agent in the agent and model menu next to the send button at any point. The new agent starts its own session and gets a short summary of the thread first: what you asked, the files changed so far, the last reply, and what's still open. Switching back later starts a new session the same way.
- A finished run shows how long it took, its cost (Claude Code), and the tokens it used (Codex).
- **Can run commands** (on by default, in the agent and model menu next to the send button) lets the agent run tests and builds in its folder. Turn it off for edit-only runs; the button then says **Edit only**.
- **Stop** ends the current run. Your changes so far stay in the feature's folder.
- You can send a message while the agent works. Claude Code gets it right away, in the same run. Codex can't take messages mid-run, so the message waits above the message box under **Queued** and goes out as the next turn when the run ends. Messages with attached files always wait for the next turn. Several queued messages go out together, in the order shown.
- In the queue, **Edit** rewrites a message, the arrows (or **⌥↑**/**⌥↓** on a focused row) change the order, and **×** removes one. **Send now** sends the whole queue at once: while the agent works, Claude Code gets plain messages in the running session; otherwise the run stops and the queue goes out as the next turn. If you press **Stop**, queued messages stay unsent until you press **Send now**.
- The agent and model button next to the send button picks the agent (before the first run), the model and effort for this chat, and **Fast mode** for Claude Code's Opus and Fable (quicker replies, billed at a higher rate). Claude Code lists Fable, Opus, Sonnet and Haiku; Codex lists the models it shows in its own picker. The pick stays with the feature. **Use for new chats in this repository** saves it as the repository's default in `threadline/config.json`, which also applies to design, spec and docs runs.
- The ring beside it shows how full the agent's context window was after its last reply, for example 34% of 200k tokens. It turns orange past 85%. Claude Code updates it with every reply; Codex when each turn ends.
- Paste an image (⌘V), such as a screenshot, to attach it like a dropped file. Type **@** to mention a file in the feature's folder: matches show as you type, **↑**/**↓** move, **Enter** or **Tab** puts the path in the message. In an empty or unchanged message, **↑** brings back your earlier messages in this chat and **↓** returns to your draft.
- **⌘F** finds words in the chat; **Enter** and **Shift+Enter** step through the matches.
- Save a message you send often with the bookmark button next to **+** (**Save this message as a prompt**). Insert it from the same menu, by typing **/** at the start of a message, or from ⌘K (**Insert prompt**). Saved prompts are kept per repository on this Mac.

### Rewind, fork and compact

- Hover a message you sent and press the rewind button to go back to before it. Pick **Chat only** (the files stay), **Chat and files** (the feature folder goes back too) or **Files only** (the chat stays). The right panel lists every file that changes before you confirm. After a chat rewind the message is back in the box, so you can change it and send it again.
- Threadline saves the feature folder before each agent run and before each message you send while it works, so files can go back to any of those messages. A message sent while the agent worked goes back to where the agent read it. A rewind can be undone for 10 minutes with **Undo** on its line in the chat, until the agent runs again. **Show what was rewound** shows the messages it took out.
- **Fork from here** under a finished reply starts a new feature that goes on from that reply, with its own folder and branch. The original chat stays as it was. The rewind panel lists the forks of a chat.
- Type `/compact` to have the agent shrink its context. The chat before it folds under one line with the token counts and the agent's summary; **Show the full earlier chat** opens it. `/clear` makes the agent start fresh with your next message; the earlier chat stays in the thread. Typed while the agent works, both wait under the chat and run when it finishes, in the order you typed them.
- Codex can't pick a conversation up part-way, so rewinding or forking a Codex chat puts the files back and starts a new Codex thread that is told the chat up to that point. `/compact` needs Claude Code.

### Helpers

When the agent hands work to subagents or starts commands in the background, its reply says **Started N helpers** and a **Helpers** strip sits above the message box with each helper's state and time. Click one to see what it was asked, the steps it took and its result in the right panel. **Stop** ends one helper and lets the agent go on. **Message it** stays off: Claude Code takes messages for a subagent only from its own app, so tell the main agent instead. Background commands end when the agent's run ends.

## Cloud machines

**Cloud** at the top of a feature asks where it should run: this Mac, or a machine made with your own account. Docker runs a container on this Mac from the repository's dev container image (or `node:22-alpine`); a remote host you added gets a folder in its home over `ssh` (it is never stopped or billed); GitHub Codespaces, Fly.io, Daytona and E2B use their CLIs. A provider that can't be used yet says why and shows the command that fixes it, such as `gh auth refresh -h github.com -s codespace`, or `open -a Docker` when Docker Desktop is installed but not running. Providers marked **Not tried yet** follow their CLI's documentation but haven't been tried end to end.

Pick how long the machine may sit idle (10 min, 20 min or 1 h), then **Start in the cloud**. From then on, each message copies the feature folder up first, the agent runs on the machine with its steps in the chat, and what it changed comes back to the feature folder when the run ends, so the Code tab, checks and shipping work as usual. The agent signs in there with `ANTHROPIC_API_KEY` or `OPENAI_API_KEY` from your environment, or in the machine's shell (**Open in Terminal**). **Install claude there** installs the CLI with npm when the image doesn't have it.

The bar above the stages shows how long the machine has run and what it has cost so far. **Stop** pauses it; the next message (or **Start**) starts it again. **Bring it to this Mac** brings the last changes back and deletes the machine.

## Computer use

Agents can check desktop apps (not only web pages) with `threadline-computer`: open an app, read its window, click, type, press keys, take a screenshot and quit without saving. The first time an agent wants an app, the chat asks you: **Allow for this feature**, **Always in this repository** or **Don't allow**; the run waits for your answer. Each action shows in the chat with its screenshot, and **Watch replay** pages through them (← →). Apps allowed always are listed in Repository setup, where you can take them back.

For a macOS app, Repository setup offers a starter journey command (`threadline/journeys/macos.sh`) that drives the app this way; put a screen's steps in `threadline/journeys/macos/<screen id>.sh`. Journey commands can use the same tool: run in a journey, `threadline-computer type TextEdit "hello" --step "Write a line"` adds a step with its screenshot to the run.

macOS asks once to let Threadline control your computer (Privacy & Security → Accessibility) and record the screen (Screen Recording). Apps can't be driven while the Mac is locked.

## Sessions

**Sessions** in the sidebar lists every Claude Code and Codex chat for this repository and its feature folders, including ones you started in a terminal or your editor. Threadline reads them from `~/.claude/projects` and `~/.codex/sessions`; nothing is copied.

- Filter the list by **In Threadline** or **Started outside**, and by agent.
- Sessions that start with the same words are one row with a count; click it to see each one. **System runs** shows the runs a tool started for itself, such as looking for clean-ups, naming a chat or a step of a feature that is no longer here.
- In a session, what Threadline sent for you is one folded line that says what was asked. Click it to read the instruction itself.
- Type in the search box to search the full text of every session: what you asked, what the agent said and its tool calls. Results are grouped by session, newest first, with the words marked. Click a line to open the session at that message. Put a phrase in double quotes to match it exactly; file names, issue keys and addresses such as a pull request link work too.
- **All repositories** searches every repository in the sidebar. **I asked**, **Agent said** and **Tool calls** narrow it to one side of the conversation, and the time menu to the past day, week, month or year.
- ⌘K finds the same messages: matching sessions show under **Sessions**, and Enter opens one at the message.
- The search index is a file in Threadline's app data on this Mac. It is filled from the agents' session files as you search; the first search over a long history says how far it is and shows the rest a moment later.
- Click a session to read it. **Open FEAT-n** goes to the feature it belongs to.
- **Continue in a new feature** takes a session over: Threadline makes a feature for it and the agent picks the conversation up in the feature's own folder. **Continue in a feature…** does the same in a feature you already have. A Claude Code session goes on in a copy, so the saved one stays as it was; a Codex thread is resumed as it is.

## Spec review and done-when

- Describe a feature in one line and the agent drafts the whole spec (**Draft the spec**, or by itself when you start a feature from **New feature**): the problem, who it's for, **Done when**, **Out of scope**, the screens it touches picked from the map (a screen that doesn't exist yet is marked **New**), draft journeys and risks. What only you can decide comes back as questions to click. It never overwrites a spec you already wrote.
- The Spec tab reads as a document. **Edit** switches to the Markdown. On the right: each Done-when item with its latest status, journey results, the screens with their latest screenshot (click one to open its screen page), the decisions, and **History**: every version, from the request through the agent's draft and your edits to the approved one. Pick a version to see what changed since.
- **Wider** hides the chat for the Spec, Design and Build steps.
- Drag the line between the chat and the stage to give either more room; double-click it to go back to the step's default. ⌘\\ hides the stage so the chat fills the window, and pressing it again brings the stage back.
- **Ask the agent to review** has it read the spec and the code (without changing files). It comes back with up to 5 questions, each with answers to click.
- Approve stays locked until every question is answered. Answers are added to the spec under **Decisions**.
- Before approving, the chat box asks the agent about the spec instead of starting a build. The agent answers from the spec and the code without changing files. When its answer means the spec should change, it lists the lines to add; **Add to spec** puts each one under **Done when** or **Decisions**.
- While building, the agent reports each Done-when item as done, partly done or not done. You see this on the Changes tab.
- **Check against the spec** on the Checks tab has the agent verify each item. When all of them pass, QA is done.

## Preview, terminal and review comments

- **Preview** (top right of a feature) runs your app from the feature's own folder, with the command and address from Repository setup. It appears once the address answers. Reload, open in the browser, or stop it from there.
- **Terminal** opens real shells in the feature's folder. Use **+** for a new tab, the split buttons (or ⌘D and ⇧⌘D) to put shells side by side or one under the other, and drag the line between them to resize. ⌘⌥ with an arrow moves to the pane on that side, ⇧⌘↵ lets one pane fill the tab and brings the others back, ⇧⌘W closes a pane, and a double-click on a pane's title names it. ⌘F finds text in a pane's output as you type, with **Aa** for case and **.\*** for a regular expression; ⌘K clears it. A file path in the output opens in **Files** at its line, a localhost address opens in the feature's **Browser** pane, and other links open in your browser. Select text and press ⇧⌘L (or the speech-bubble button) to put it in the chat. Pictures printed with the iTerm2 inline protocol or sixel show in place. The text size and **Terminal drawing** (GPU or Standard) are in **Settings → Appearance**.
- **Device** shows a simulator, an emulator or an Android device next to the chat. With none running it offers to boot one (it starts without a window); with one running, **Attach** shows its screen. Click the picture to tap, hold to long-press, drag to swipe, and type with the picture focused. The bar presses Home and Lock (and Back, Recents and volume on Android), rotates an Android device, opens an address or an app link, types text, takes a screenshot or a 5 second recording, and installs a build from the feature folder (`.app` for the simulator, `.apk` for Android). Agents drive the same device with `threadline device …`; the pane says **An agent is driving**, lists what it did, and **Take over** makes it wait until you **Hand back**. iOS needs Xcode and `idb`, Android needs `adb`; when one is missing the pane offers the install. A simulator can't be turned or pinched from here.
- **Commands** in the terminal's bar (⇧⌘P in a pane) lists commands you saved for the repository and the scripts its folder declares: package.json scripts, Makefile targets and justfile recipes. Click one to run it in the focused pane, or use the split icon on its row for a new pane. A saved command may use `{branch}`, `{worktree}`, `{feature}`, `{repo}` and `{base}`; they are filled in for the feature you are in. ⌘K offers the same commands as **Run in terminal: …**. Shells keep running when you close the window, and your tabs come back the next time you open the app. If the background service restarts, each pane starts a fresh shell and shows what it had before, dimmed, above a "Restored from before restart" line.
- **Add agent** starts another Claude Code or Codex session in a pane, in the same folder and branch, so two agents can work on one feature. The bar under the panes lists the agents on the feature.
- **Continue this chat here** opens the chat's agent session in a pane, so you can keep talking to it in the CLI (for Codex, `codex resume`; the first time, Codex asks whether you trust the folder). **Continue in Terminal.app** (or **Open in Terminal.app** before the agent has run) does the same in macOS Terminal.
- On the Build step, click a line number (or the **+** at the end of a line) to leave a comment, in either layout. Comments collect at the top of the panel. **Send to the agent** sends them all as one message.

## Reviewing changes

The Build step opens on **Progress**: the latest run with its plan and each step with how long it took, the Done-when items as the agent reports them, the screens the feature changes with their latest screenshot, and the changed files by folder with added and removed lines.

The Build step's **Changes** view shows every file the agent changed, coloured by language:

- **Split** puts the old and new lines side by side; **Unified** shows them in one column. **Wrap** wraps long lines, **Hide unchanged** folds unchanged lines down to three around each change (click a fold to open it), and **Hide whitespace** leaves out changes that only touch spaces.
- The file tree on the left groups files by folder with A (added), M (changed) or D (deleted). Tick a file as **Viewed** and it folds away; the count at the top says how many you've seen. Marks are kept per feature, and a file that changes again comes back unticked.
- **]** and **[** go to the next and previous file, **J** and **K** to the next and previous change, and **V** marks the current file as viewed.
- **Since last review** shows only what changed after the last time you marked every file viewed, such as the agent's next round of fixes. Marking the last file viewed sets that point; until then the button is off.
- The agent can leave a short note on a line it changed (a trade-off, a guess, something to check). Notes show under their line with the agent's name; **Reply** opens a comment on that line.
- A changed image shows before and after, side by side or stacked with a handle to swipe between them.
- **Wider** hides the chat to give the diff the whole window; **Show chat** brings it back.
- Large diffs stay fast: only the lines on screen are drawn.

## Committing by hand

The Build step's **Commit** view shows what isn't committed yet in the feature's folder. Nothing is staged for you; the agent's changes start unticked. With nothing ticked the button reads **Commit all N files** and commits everything; with the message empty it is drafted for you first.

- Tick a file to include it. Click a changed file's name to see its parts, and tick only the parts you want; the file then reads **Some parts**. New and deleted files go in whole.
- **Write it for me** drafts the message from the spec and the staged diff, never from the agent's last reply: the subject is the feature title in the style of the repository's recent commits (a `refactor:`, `fix:` or `feat:` prefix when most of them have one), and the body says what the feature is for (the spec's Problem, else what was asked) and what the staged files change (how many, added or modified, where, lines). A commit recipe in [Repository setup](#repository-setup) replaces that layout. Edit it, then **Commit** (or ⌘Enter).
- **Amend the last commit** rewrites the feature's own last commit with what's staged and the new message. It's off when the branch has no commit of its own yet, when that commit is already pushed, or once the feature has shipped.
- You don't have to commit anything: **Ship** commits whatever is left and goes on as before.
- Drop files or images on the chat, or press **+** next to the message box, to attach them. The agent can read them.
- The bar above the preview has **back**, **forward**, **reload** and the address. Type a path such as `/cart` or an address of your app and press Return; other sites open in your browser instead.
- **390 · 768 · 1280** show the page at phone, tablet and desktop widths, **Fit** fills the panel, and **Custom** takes a width and height. The rotate button swaps them.
- **Browser profile** (the menu next to the picker) keeps separate cookies, so you can be signed in as an admin in one profile and as a shopper in another. **Default** and **Guest** are always there; Guest starts empty every time the preview starts. **New profile…** adds one. Sign in inside the preview once and the profile stays signed in, for the preview and for screen captures (**Sign in to the page…** on the Design step uses the same profile). Cookies are kept by Threadline's preview proxy, so https cookies marked Secure work too. Cookies a page writes from its own script stay with the profile too.
- **Import cookies…** copies one site's cookies (and its subdomains') from Chrome, Arc, Brave, Edge or Safari into the current profile. Threadline asks first, and macOS asks before Threadline can open the browser's cookie key. When the browser has more than one profile of its own, pick which one. Safari keeps its cookies private: give Threadline Full Disk Access in System Settings → Privacy & Security to import from it.
- **Console** lists what the page logs, its errors and requests that failed (status 400 and up), with a red count when there are errors. **Send errors to agent** sends the errors with the page address as a message. The inspector button opens the window's Web Inspector, where the preview is one of the frames.
- **Env** shows the variables the preview gets and which `.env` files load for this feature. Tick other files to give this feature its own pick, or **Use the repository's files** to go back. Restart the preview to use a change.
- **Annotate** (⌘⇧A) pins notes to elements of your running app, in the Preview and in the Browser. Hover outlines an element, a click opens a box beside it, and Enter adds the note: it gets a numbered pin on the element and a row in the **Notes** list with its selector, the source file when the page says which one draws it, and a picture. Keep clicking to add more; Esc stops. **Send N notes to the agent** sends them as one message. A note's row has resolve, delete and, once sent, send again; agents mark notes resolved as they finish (`threadline browser notes resolve 2`), and reopening one makes it wait to be sent again. Notes are kept with the feature on this Mac. In the Browser, annotating only reads the page, so an agent that is driving keeps driving.
- **Pick an element** in the preview, then click any part of your running app. It is outlined as you hover; Esc stops. The element goes into the message box as a chip, and the agent gets its CSS selector, text, position and a screenshot of it as it looks right now (an open menu, text you typed) with your message. Picking works for `http://` and `https://` preview addresses; Threadline serves the preview through a small local proxy that adds the picker.

## Files

**Files** (top right of a feature) shows the feature's own folder: the explorer on the left, open files as tabs on the right.

- **+** and the folder button at the top of the explorer add a file or folder in the folder you last picked. Hover a row for **Rename** (or press F2) and **Delete**. A delete can be undone for 10 seconds, and **Recently deleted** at the bottom of the explorer puts back anything deleted in the last hour.
- Drag a file or folder onto another folder to move it. Drop files from Finder onto a folder to copy them in; a name that's taken gets a number.
- The explorer leaves out what `.gitignore` ignores. **A** marks added files and **M** changed ones; a dot on a folder means something inside changed. **Changed** lists only those files.
- Press **⌘P** anywhere on the feature to find a file by name. Type parts of the path in any order (`cart sum`), add `:12` to jump to line 12, or type just `:12` for the open file.
- Edit and press **⌘S** to save. The agent works in the same folder, so it sees your edit. If the agent changed the file while you were editing, choose **Keep mine** or **Use theirs**. A file you didn't touch reloads by itself.
- Files over 1 MB open read-only. Before the agent has started building, the feature has no folder yet, so Files shows the repository, read-only.
- **Add to chat** puts the file, or the lines you selected, into the message box as a chip. The agent gets the path and the selected code with your message.
- Images, PDFs, Markdown, Mermaid diagrams (`.mmd`) and CSV or TSV tables open in a viewer. Markdown, diagrams and tables have a **Source** switch for editing.
- A changed image opens next to how it looked when the feature started: **Side by side**, or **Swipe** to drag a divider across both.
- Drag a diagram to move it; pinch or ⌘-scroll to zoom, and **Fit** to see it whole.

## Shipping

- **Merge into main** asks before it merges, since a local merge can't be undone from here.
- No `origin` yet? The pull request option offers **Publish to GitHub**, which first shows the account, the repository name, that it will be private and the branch it pushes, and on **Publish privately** makes that repository with the GitHub CLI and pushes; or **Add remote** with the address of one you already have. When the record is kept on this Mac, both are folded under **Put this repository on GitHub or add a remote**.
- **Ready to merge** lists what's done: the spec, the design, each Done-when item and the checks. After a pull request, it also shows the CI checks and review comments.
- **Pull request text** is drafted from the agent's summary of the build run that made most of the change (a later run that only ran tests or touched it up doesn't replace it), the Done-when progress, the decisions and the checks. Edit the title and description before you open it.
- **Open as a draft** opens the pull request as a draft. **Ready for review** on the Ship step takes it out of draft.
- Once the pull request is open, its CI checks and review comments appear on the Ship step. **Send to the agent** hands failures and comments over in one message. When it's done, **Push changes** updates the same pull request.
- **Merge** merges the pull request on its host after you confirm, with **Squash and merge**, **Merge commit** or **Rebase and merge**. Only the methods the repository allows are offered, and the one you used last is picked next time.
- **Merge when checks pass** turns on GitHub's auto-merge while checks or required reviews still hold the merge back (the repository has to allow auto-merge). **Turn off** cancels it.
- Threadline keeps checking open pull requests in the background, every 30 seconds while checks run and every 2 minutes otherwise, backing off when GitHub can't be reached. When GitHub merges the pull request, the feature moves to Shipped, even if you never opened the Ship step. A pull request closed without merging asks you to open a new one.
- **Review comments** on the Ship step shows each conversation from the pull request: the file and line, who said what, and whether it's resolved. Reply in a thread, comment on the pull request, **Resolve** or **Reopen**, and add or take back reactions (icons). **Draft a reply** has the agent read the code (changing nothing) and write a reply into the box, marked as not sent; edit it, then send. **Ask agent to change it** sends that one conversation to the agent. Resolved conversations fold away at the bottom.
- **Stacked pull requests** on the Ship step lists the features stacked with this one, top first, with each pull request's state (draft, auto-merge on, open, merged), its checks, and what happens when the one below merges. Click one to open it.
- **How it got here** shows the feature's history: spec, questions, designs, agent runs and their cost, checks and shipping.

### Git hosts

Threadline reads the repository's `origin` to know where pull requests live. Connect hosts in **Settings → Git hosts** (see [Connecting accounts](#connecting-accounts)); tokens are saved in the macOS keychain.

| Host | Connect with | Opens | Notes |
|---|---|---|---|
| GitHub | The GitHub CLI (`gh auth login`) | Pull requests | Every feature above |
| GitLab | Server address (gitlab.com or your own) and a personal access token with the `api` scope | Merge requests | Auto-merge is GitLab's "merge when pipeline succeeds"; a draft gets the `Draft:` prefix |
| Bitbucket Cloud | Atlassian account email and an API token | Pull requests | No auto-merge and no reactions; Bitbucket's API has neither |
| Azure DevOps | Organization address and a personal access token (Code read and write) | Pull requests | Auto-merge is auto-complete; reactions are likes only |
| Gitea / Forgejo | Server address and an access token | Pull requests | A draft gets the `WIP:` prefix; conversations can't be resolved through Gitea's API |

GitHub and Gitea have been run end to end against real servers. GitLab, Bitbucket and Azure DevOps are built from their API documentation and tested against recorded answers, not yet against a live server; Settings says so next to them. A self-hosted GitLab or Gitea is recognized once its address is saved.

## Settings and agents

- **Settings**: theme, notifications (with sound) and whether new chats can run commands by default. Mute a single feature with **Mute** at the top of its screen.
- **Feature folders** (in Settings): keep a folder, remove one, or remove every shipped one at once. Removing keeps the branch and history. The folder comes back the next time the agent runs.
- **Repository setup → Feature folders**: a command that runs once in each new folder (such as `npm install`), untracked files to copy in (such as `.env`), and heavy folders to share (such as `node_modules` or `.venv`). Shared folders go in before the setup command runs, each one as a **Clone** or a **Link**. A clone takes no extra disk space on APFS until a file in it changes, and each feature has its own copy; where cloning isn't possible (another volume or file system) it falls back to a link. A link makes every feature folder use the repository's one folder, so a change in one shows in all. For pnpm, which already links from its store, sharing `node_modules` saves disk space rather than time.
- **Open in**: the button at the top of a feature opens its folder in your editor: VS Code, Cursor, Zed, Xcode, IntelliJ IDEA, WebStorm, PyCharm, GoLand, RustRover or Android Studio, whichever are installed. The arrow next to it lists the other editors, terminal apps (Terminal, iTerm, Ghostty, Warp) and Finder; ⌘K has the same choices. If the agent hasn't made the folder yet, opening makes it. Pick the default app in **Settings → This Mac**.
- **Keep the Mac awake** (Settings → This Mac): **While agents work** (the default), **Always** or **Off**. While it's on, the background service holds macOS `caffeinate`, so the Mac doesn't sleep in the middle of a run; the display can still turn off. The status row at the bottom of the sidebar shows a sun while it does; click the row for the details.
- **Before map runs** (Settings, per repository): **Fix the Mac without asking** (on) and **Install missing tools without asking** (off) decide what getting ready may do on this Mac without a prompt; see **Get ready before runs** under Map.
- **Run storage** (Settings, per repository): how much disk the map's runs take (total, videos, run count), **Clean up now**, how many of each screen's newest runs keep their video (2) and the size limit (1 GB); see **Runs** under Map.
- **What agents can use** (Settings): which parts of your own Claude Code setup (`~/.claude`) agent runs pick up.
  - **Tools only** (the default): your MCP servers (from `~/.claude.json`), skills, subagents and commands. Your hooks, plugins and permission rules stay out, so a personal hook can't rewrite the agent's replies and Threadline's permissions decide what runs. The section lists the MCP servers and skills a run will see, and what was left out.
  - **Everything**: all of `~/.claude`, including hooks, plugins (with their skills and MCP servers) and permission rules.
  - **Off**: only the repository's own `.claude` settings.
- **Refused tools**: the agent can edit files in the feature folder and, when commands are allowed, run them. Anything else (an MCP tool, a web fetch, a file outside the folder) is refused the first time, and the chat shows it under **Not allowed yet**. **Allow once** lets the next run use it and asks the agent to try again. **Always in this repository** saves the rule to `threadline/config.json` (`allow_tools`) for every run. For an MCP tool, **All <server> tools, always** allows every tool of that server (`mcp__<server>__*`). Under **What agents can use**, **Allow all** next to a server does the same before the agent asks, **Allow all my MCP servers without asking** allows every server in `~/.claude.json` in every repository, and **Always allowed** lists the saved rules with **Remove**. Read-only runs (spec review and questions) never get these tools.
- **Agents**: what's running now (with Stop), plan limits per agent, spend per agent today and over 7 days, and recent runs with their duration, cost and result.

### Resources and hibernation

**Agents → Resources** (or the CPU and memory line in the status row at the bottom of the sidebar, or ⌘K **Resources**) shows what Threadline runs right now and what it costs this Mac.

- **This Mac**: the chip, how busy the CPU is, memory in use and free disk.
- **By feature**: each feature with its agent run, agent terminals, terminals, preview server, commands and journey runs, with CPU, memory and whether it's **Working**, **Idle** or **Hibernated**. **Stop** ends one part; for an agent terminal it hibernates it instead, so the session can go on. The background service is listed last.
- **Feature folders**: how much disk each feature folder takes, with **Remove** (the branch and thread stay; the folder comes back on the next run).
- When macOS reports memory getting tight and Threadline holds something it could stop or put to sleep, the status row says so with an orange dot (red when it's critical) and Resources offers **Hibernate idle now**. When there's nothing of Threadline's to let go, it only notes the pressure in the row's details.

**Hibernate agents and dev servers idle for** 15 min, 30 min (the default), 1 h or **Never**. A preview server hibernates when the feature's preview, chat and terminal haven't been open for that long; an agent terminal (Claude Code or Codex in a pane) when nothing was typed into it or shown by it. A feature whose agent is working never hibernates, and plain shell terminals keep running. A hibernated feature keeps its chat, files and terminal history: opening the preview starts it again, and opening the terminal tab (or **Wake**) starts the agent again with `claude --resume` or `codex resume`, so the conversation goes on where it was. Hibernated parts stay listed, with the agent session each terminal resumes, even after the background service restarts.


### Ports

**Ports** on a feature (⋯ → **Ports**, or the chip in its header once something is listening) lists the servers that feature is running on this Mac: the port, the address it listens on (`*` is every network interface), the command, who started it, its pid and how long it has been up. The count next to **Ports** is how many are open.

- A server belongs to a feature when something Threadline started for it stands above the listening process: a terminal, an agent terminal, the preview, a command, an agent run or a journey run. A server whose starter has ended still counts while it runs in the feature's folder (**Feature folder**). Other programs on the Mac, and the helper ports Claude Code and Codex keep for themselves, are not listed.
- Hover or focus a row for its actions: open it in the feature's **Browser** pane, open it in your browser, copy the address, or stop it. Stop asks first; it asks the process to quit and ends it after two seconds if it hasn't. Stopping the preview's or a command's port stops that preview or command, so its pane shows it stopped.
- When two features want the same port and one of them is listening on it, a line with an orange dot names both: the other one also listens on it (on another address), couldn't start because the address was taken, or has a running preview whose address points at the port, so it shows the first feature's app.
- **N ports open** in the header of Brief and All work, ⌘K **Ports** and ⌘⌥P (which opens the feature's own Ports while you are on one) list every repository's ports by feature.
- From a terminal or an agent: `threadline ports`, `threadline ports FEAT-3`, `threadline ports --all`, each with `--json`; over MCP, `list_ports`.

Ports are read with `lsof` and `ps` only while a ports view or count is on screen. Repositories on SSH hosts and cloud machines are left out, and so are ports Docker publishes (they belong to Docker, not to the process in the container).

### Dictation

Hold **⌥Space** (or the microphone button next to **+**) in the message box, talk, and let go: the words go in where the cursor is. A quick tap starts listening and another tap stops it; **Esc** cancels. The bar above the message box shows the words as they come and how long you've talked.

- **Settings → Voice**: the dictation language (**Auto** follows the app language, or English or 한국어) and **Send when I let go**, which sends the message as soon as the words are in after a hold.
- Speech is turned into text on this Mac and nothing is uploaded. On macOS 26 and later the first dictation in a language downloads Apple's speech model once; on macOS 12 to 15 macOS also asks for Speech Recognition permission.
- macOS asks for the microphone the first time. If it was refused, the bar says so with **Open System Settings** (Privacy & Security → Microphone).

### Plan limits

**Agents → Plan limits** shows, for each agent account, how much of its 5-hour and weekly limits is used and when each resets ("resets 14:20", "resets Fri 09:00"). Claude Code also shows per-model weekly limits when your plan has them. The message box shows the same in short next to the agent ("5-hour 42% · Weekly 68%"); it turns orange from 80% and red when a limit is used up.

- Threadline reads them with the sign-in the agent already has: Claude Code's in the macOS keychain (or `~/.claude/.credentials.json`; `CLAUDE_CONFIG_DIR` is respected), Codex's in `~/.codex/auth.json` (`CODEX_HOME` is respected). The sign-in is sent only to the agent's own service (`api.anthropic.com` or `chatgpt.com`) and is never stored or logged by Threadline.
- Readings are kept for 5 minutes while the window is open and taken again after each run. **Refresh** asks right away. If the service can't be reached, the last reading stays with a note, and Threadline waits longer before asking again.
- Claude Code also reports its limits while it runs, and Codex keeps them in its session logs; Threadline uses those when the account can't be asked.
- **Signed in with an API key**: there are no plan limits to show.
- **macOS asks whether `security` may use "Claude Code-credentials"**: choose **Allow** (or **Always Allow**). If you deny it, the card says so and Threadline doesn't ask again for an hour; **Refresh** asks again.

When a run stops because a limit is used up, the thread says so: "Hit the rate limit, resumes 14:20". Shortly after the limit resets, the run goes on by itself: a build continues where it stopped, together with anything you queued meanwhile; a design round, a design revision, a spec review, a spec question or a spec check runs again as you asked it. **Don’t go on** under the thread keeps it stopped.

### Accounts

**Settings → Accounts** lists every Claude Code and Codex account Threadline can run with: who is signed in, the plan, how much of the limit that runs out first is used, and when it resets.

- The first account of each agent is the agent's own sign-in (`~/.claude`, `~/.codex`, or whatever `CLAUDE_CONFIG_DIR` / `CODEX_HOME` says).
- An agent that isn't signed in shows **Sign in** on the Agents page and under a run that failed for that reason; it runs the same sign-in as below for the account the agent uses.
- **Sign in to an account** (or **Add account** on an agent) makes a new folder for the account under Threadline's data folder and runs the agent's own sign-in there in a terminal inside Settings: `CLAUDE_CONFIG_DIR=… claude auth login` or `CODEX_HOME=… codex login`. Finish signing in in the browser the CLI opens; the sheet says **Signed in as …** when it's done. **Use Terminal instead** runs the same command in Terminal.app; until it's done the row shows **Not signed in yet** with **Sign in**. **Cancel** before signing in removes the new account. Threadline never sees your password or copies the sign-in; the CLI keeps it (Claude Code in the macOS keychain, Codex in the folder's `auth.json`). If Terminal doesn't open, the row shows the command to run yourself.
- A new account's folder links your own settings, `CLAUDE.md`/`AGENTS.md`, skills, subagents, commands and Codex `config.toml`, so runs behave the same on every account.
- **In use** is the account new runs use; **Use by default** in the **···** menu changes it. **Remove** signs the account out and deletes its folder. The agent's own sign-in can't be removed here.
- In a feature, the account chip next to the agent in the message box picks the account for that feature's runs.

**When an account hits its limit**:

- **Switch to the next ready account** (on by default): a run that hits its limit goes on right away with the next account down the list that isn't used up. Drag the rows (or use **Move up**/**Move down**) to change the order. The session moves to the next account (Claude Code's transcript, Codex's rollout file), so the agent keeps its conversation. If the service turns the moved session down before the agent says anything, the run starts fresh with a short handoff (recent requests, changed files and the agent's last words). New messages go to the next ready account until the first one resets.
- **Continue paused runs after the reset** (on by default): when no account is ready, the run waits and goes on by itself when the first account resets.
- **Tell me when it switches**: a line in the chat, such as "Switched Codex to dev@example.com — you@personal.dev hit its limit. Back to it after 14:20."
- **Clone from GitHub** on the welcome screen takes `owner/repo` or a URL, asks where to put it, then opens it.

### More agents

Besides Claude Code and Codex, Threadline runs other agent CLIs through its generic driver: Gemini CLI, OpenCode, Aider, Cursor Agent, Amp, Qwen Code, Goose, Copilot CLI and Crush. Each one that's installed shows in **Settings → Agent CLIs** and in the agent picker of the message box. The agent runs in the feature's folder like any other, and its replies, steps, file changes and token use show in the chat.

- **Add another agent** lists the ones not found on this Mac. Pick one to see the command that installs it and what it needs first (usually signing in once in a terminal), then **Check again**.
- **Custom command…** adds any CLI that takes a prompt and prints its work:
  - **Command** and **Arguments**: `{prompt}` in the arguments is where the prompt goes.
  - **Prompt goes in by**: **Argument**, **Stdin** (written to the program, then closed), **Typed** (typed into a running program, for agents that wait at a prompt; messages you send mid-run are typed the same way), or **JSON** (Claude Code's stream-json user messages on stdin, for agents with that input mode such as Amp's `--stream-json-input`; messages you send mid-run reach the agent right away and the run ends after the last one is answered).
  - **Reads tool calls from**: **JSON lines** for agents that print one JSON event per line (the shapes of Claude Code, Gemini CLI, OpenCode, Goose and Copilot CLI are understood), or **Plain text**, where each paragraph becomes a reply.
  - **Done when**: **It exits**, or **Prompt shows** with the text the agent prints when it waits for input.
  - **More options**: arguments added when commands are allowed (such as `--yolo`), for read-only runs (such as `--plan`), to continue a session (`{session}`) and to pick a model (`{model}`), and the models to offer in the message box's picker.
  - **Try it on a sample** runs it once, read-only, in an empty scratch folder and shows what came back.
- **Edit** on a preset saves your version over it; **Reset** brings the shipped one back. **Remove** deletes an agent you added.
- Agents you add are kept in `agents.yaml` in the app data folder, in the same shape as the presets ([`crates/tl-agents/presets.yaml`](../crates/tl-agents/presets.yaml)).
- Agents that report no session of their own (Aider, Goose, Crush, and any added without **To continue a session**) start a new session each turn with a recap of the thread.
- **Models**: the message box's picker lists the agent's models. OpenCode and Cursor Agent are asked for theirs (`opencode models`, `cursor-agent --list-models`, kept for ten minutes); Gemini CLI, Aider and Qwen Code offer a short list of their aliases. In YAML, `models` is a fixed list and `list_models` the arguments that print one model per line.
- **Messages mid-run**: Amp runs with its JSON input, so messages reach it while it works; agents with **Typed** prompts get them typed in. Others queue them as the next turn.
- Not there yet for these agents: plan limits and accounts.

### Agent CLI updates

**Settings → Agent CLIs** shows each installed agent's version and whether a newer one is out, read from npm, GitHub releases or Homebrew and kept for an hour (**Check now** asks again). **Update** runs the command that fits how the agent was installed: `brew upgrade …` for Homebrew, `npm install -g …@latest` for npm, otherwise the agent's own updater (such as `claude update` or `opencode upgrade`). Hover **Update** to see the command first; the result shows above the list.

### Themes

**Settings → Appearance → Theme** picks **Match the system**, **Light**, **Dark**, **Solarized light**, **Solarized dark** or **High contrast**; ⌘K has them too.

**Import theme…** reads a JSON file:

- Threadline's own: `{ "name": "…", "base": "dark", "tokens": { "--tl-panel": "#1f1d2e", "--tl-ink": "#e0def4" } }`. `base` is `light` or `dark`; tokens it leaves out come from that base. Only color tokens are used, as hex.
- A VS Code color theme (`{ "name", "type", "colors" }`): its editor, sidebar, button and border colors are mapped onto the tokens.

The theme shows right away as a preview, with the contrast of text on panels, secondary and muted text, text on buttons, the accent and the sidebar, against WCAG's 4.5:1 for text and 3:1 for the accent. **Use this theme** keeps it (even when some pairs are low); **Cancel** goes back. Imported themes stay on this Mac; the × on one removes it.

### Plugins

**Settings → Plugins** adds programs that extend Threadline: **Add a plugin…** picks a folder with a `threadline-plugin.json`, **Add the example** adds Feature pulse. A plugin is added switched off with its permissions listed; turn it on to start it. Its ⌘K commands and its sidebar panel (under **Plugins** in the sidebar) appear while it runs. **Show output** shows what it printed; a plugin that stops says why. Writing one: [plugins.md](plugins.md).

## Issues

- Paste a pull request's address, an issue's address (GitHub, Linear or Jira) or an issue key like `ABC-123` into ⌘K or the **New feature** box. If a feature or a collected thread is already tied to it, Threadline shows it and opens it. Otherwise **Start from this pull request** makes a feature whose folder starts on top of the pull request's branch, with the pull request's title, text, open review comments and failing checks as its spec, and **Start from this issue** makes one from the issue.
- **Links** (⋯ at the top of a feature) lists its issue, its pull request and any address you attach there. Paste an address and press **Add**; hover a row and press × to detach it. Pasting any of those addresses, the issue key or `#12` into ⌘K finds the feature again.
- **New feature → From an issue** lists open GitHub issues for the repository, or Linear and Jira issues assigned to you. Pick one to start a feature with the issue as its spec. With no tracker connected, the same sign-in rows as Settings → Issues show right there, so one click connects and the issues appear.
- The pull request links back to the issue: `Closes #12` for GitHub, `Fixes ENG-12` for Linear, the key for Jira. The issue's key also shows at the top of the feature.
- Connect them in **Settings → Issues** (see [Connecting accounts](#connecting-accounts)). Jira needs a registered app or your site, email and an API token.

### Linear issues in Threadline

**Issues** in the sidebar is your team's Linear, inside Threadline.

- **Connect** on the card that shows the first time: open Linear → Settings → Security & access, create a personal API key, paste it and press **Connect**. Threadline checks it with Linear and keeps it in the macOS keychain. **Or sign in with your browser** uses the same sign-in as Settings → Issues. Then tick the teams this repository shows (a workspace with one team skips this); change them later under **⋯ → Teams…**.
- **Tabs**: **My issues**, **Active cycle**, **Backlog**, **All issues** and **Project** (pick one). **List** groups by status in Linear's order; **Board** has a column per status, and dragging a card to another column changes its status.
- **Keys**, while the list has the keyboard: `J`/`K` or ↑↓ move, `Enter` opens the issue, `S` status, `A` assignee, `P` priority, `L` labels, `C` new issue, `/` search. Each opens a small menu: type to narrow it, Enter to pick. Clicking a row's status, priority or assignee opens the same menu.
- **Filter** narrows by assignee, label and priority; each filter shows as a chip you can remove.
- **An issue is a page.** Click its title to rename it (Enter saves). Click into the description and type: it is the same editor as Docs (`/` for blocks), saved to Linear a moment after you stop; the line under it says **Saved to Linear**. **Sub-issues**, **Relations** and **Links** each have a **+**; a sub-issue's status changes from its row. **Activity** is the history and the comments together: write at the bottom (⌘Enter sends), hover a comment for **Reply**, and your own for **Edit** and **Delete**.
- **New issue** (`C`): a title, a description and the properties as chips. **Template** fills them from one of your workspace's Linear templates.
- **In Threadline** on an issue's page is the work behind it: features started from the issue, outside work collected under its key (see All work), pull requests with their checks, decisions caught and docs touched. Going the other way, a feature and a collected thread show their issue with its current status at the top; click it.
- **Start work** (top right of an issue) makes a feature with the issue as its spec. Tick **Move the issue to In Progress** or **Assign it to me** if you want Linear changed; neither is ticked unless you tick it, and your choice is remembered for the repository.
- **Post update…** drafts a comment from the work: pull requests and their checks, what changed, decisions, docs. It opens as a preview; **Edit** changes the text. Nothing is posted until **Post to …**.
- **⋯ → Automation…** holds the only changes Threadline ever makes to Linear by itself, and both are off until you tick them, per team: **when a pull request opens for an issue, move it to In Review**, and **when its pull requests have merged, move it to Done**. A move is made once: move the issue back and Threadline leaves it. Nothing already in review or merged is touched when you turn a move on. If your workspace uses Linear's own GitHub integration, the sheet tells you; leave these off unless it doesn't already do this. **Recent moves** shows what was moved and why.
- **Report → Template → Group by** offers **Cycle** and **Project** when Linear is connected: each entry sits under its issue's cycle or project.
- **Every change is written to Linear at once.** It shows immediately; if Linear refuses it, the change is undone and a message at the bottom says which issue and why, with **Retry**. Threadline never changes an issue on its own.
- **Fresh without hammering Linear**: issues are kept in Threadline's app data, so the list opens at once. While the window is in front Threadline asks Linear only for what changed since the last read, at most every 20 seconds, and waits when Linear asks it to slow down. **⋯ → Refresh from Linear** asks now.
- **⋯ → Disconnect Linear** forgets the key and everything read with it.

From a terminal, or for an agent:

    threadline linear status                    # the workspace, the teams shown here, what is open and yours
    threadline linear list --mine               # also: <words>, --state "In Review", --assignee grace, --closed
    threadline linear show ABC-123              # the issue as Markdown; no key = the issue of this feature or branch
    threadline linear update ABC-123 --state "In Review"            # says what would change
    threadline linear update ABC-123 --state "In Review" --confirm  # changes it
    threadline linear comment ABC-123 "Fixed in #42; ready for QA." --confirm
    threadline linear create "Retry failed exports" --priority high --labels bug --confirm

`status`, `list` and `show` never write. `update`, `comment` and `create` write only with `--confirm`; the MCP tools `linear_update`, `linear_comment` and `linear_create` need `confirm: true` the same way.

### Connecting accounts

Every git host and issue tracker in Settings connects with a click:

- **Use …** appears when a sign-in is already on this Mac: the GitHub CLI, `glab`, the Azure CLI (`az`), jira-cli, or `LINEAR_API_KEY`, `GITLAB_TOKEN`, `AZURE_DEVOPS_EXT_PAT` in your shell.
- **Sign in** opens the service in your browser. Approve there and the row shows your name and picture. Threadline renews the sign-in by itself; if it can't, the row says **Signed out** with **Reconnect**.
- **Sign in with GitHub** runs the GitHub CLI's browser sign-in. The one-time code shows in the row and is copied; paste it on the page that opens.
- **Set up sign-in** shows once per service when Threadline has no app registered with it yet: open the service's app page, add the callback URL `http://127.0.0.1:53117/callback`, and enter the client ID (and the secret for Bitbucket and Jira). After that it's **Sign in**.
- **Paste a key instead** keeps the old token form for anything else.

Tokens stay in the macOS keychain. **Disconnect** removes them from this Mac, and revokes a Linear browser sign-in. The Slack bot still asks for its two tokens: Socket Mode's app-level token only comes from the Slack app's settings page.

## Bots

Start and follow features from Slack, GitHub and Linear. Open **Settings → Bots**. The bots run on this Mac, inside Threadline's background service. There's no hosted server, so they answer while the background service runs.

- **Slack**: make your own Slack app.
  1. Click **Copy manifest**, then **Open Slack apps** and create the app from the manifest. The manifest turns on Socket Mode, so Slack talks to this Mac directly.
  2. Install the app to your workspace and paste the **Bot User OAuth Token** (`xoxb-…`).
  3. Under **Basic Information → App-Level Tokens**, make a token with `connections:write` and paste it (`xapp-…`).

  After that, mention `@threadline` in a channel it's in, or send it a direct message.
- **GitHub**: uses the GitHub CLI (`gh auth login`). Comment `@threadline …` (or `/threadline …`) on an issue or pull request in a repository the bot may work in. The bot checks for new comments every 15 seconds and replies as you, with a hidden mark so it never answers itself.
- **Linear**: uses the same personal API key as **Settings → Issues**. Comment `@threadline …` on an issue; the bot checks every 20 seconds and replies in the comment's thread.

What happens in the conversation:

1. The first message starts a feature in the bot's first repository, or the one the message names by folder name. GitHub and Linear features start from the issue, so the pull request closes it. A comment on a GitHub pull request builds on top of that pull request's branch, and its pull request goes into that branch (not for pull requests from forks). The agent reads the spec without changing files.
2. Its questions come back as buttons in Slack, or a numbered list on GitHub and Linear (reply with a number or your own answer).
3. When the spec is ready, **Approve and build** (or reply `approve`) approves it and starts the build.
4. When the build is done, **Open pull request** (or `ship`) opens the pull request. Checks passing or failing, the merge and a closed pull request are posted too.
5. Other words in the thread: `status`, `stop`, `help`. Anything else goes to the agent, or asks about the spec before it's approved.

Each bot has its own permissions:

- **Repositories** it may work in.
- **Who can ask**: only the people you list (Slack member IDs or names, GitHub logins, Linear names or emails), or anyone who can reach it. Turning a bot on adds you.
- **What it can do**: **Read only** starts features and talks about the spec; **Build and ship** also approves, builds and opens the pull request.
- **Channels** (Slack) or **Teams** (Linear) to answer in; empty means everywhere.
- **Replies in**: English or Korean, whatever language Threadline itself is in. English by default.

For every bot: **Ask me before an agent starts** holds new requests under **Waiting for you** until you press **Start** or **Turn down**; **Agent** picks the agent; Bots follow **Agents at once** from Settings → This Mac: when a repository already has that many agents working, the bot says it is busy. **Bots on** at the top turns every bot off at once. **Activity** lists what each bot received and did, with links to the feature and the conversation.

## Map

- **Map** shows your app's screens by area as cards, each with its latest screenshot, a health dot and a short state: how many steps of the newest run passed (`3/3`), **Out of date**, **New**, **No journey** or **Route gone**. The line under it says the route, the health in words (passing, failing, being changed by a feature in progress, not run yet) and the features that changed it. **Grid** and **List** switch to a compact list and back; the choice is kept.
- **The map draws itself.** Once a repository is set up, Threadline reads its routes and pages (Next.js with route groups, Remix and React Router file routes or `routes.ts`, Vue Router, Expo Router, plain HTML) inside the app folder from **Repository setup**, links the tests that cover each screen as journeys, and saves `threadline/map.json` in a commit of its own (“Draft the map”). When **The map follows the code** is off, the Map opens the draft as a preview with one **Save map** instead. **Draft again from code** redrafts it later and keeps what you renamed or moved.
- Click a card to open the screen under its area: its journeys (steps, when it passes, what to watch out for, the command that checks it), its runs, and **Features that changed it**, each with whether it shipped and its newest run of this screen. **Run** (on the card when you point at it) runs its journey commands; **Keep**, **Remove from map** and **Update journey** sit on the card when the screen needs them.
- Each run is kept under **Runs** (the last 20, plus the newest pass and the newest failure). To save disk, recordings are kept only for each screen's 2 newest runs, its newest failure and runs you keep: **Keep this run** under **Runs** keeps a run and its video out of any cleanup (**Kept** lets it go again). Older runs keep their screenshots and steps, and their replay plays the screenshots. A line under the runs says how much space all runs take. Settings → **Run storage** shows the total, the video size and the run count, cleans up with **Clean up now**, and sets how many runs per screen keep video and the size limit (1 GB by default; over it the oldest videos go first, then the oldest runs, never a screen's newest pass or failure). Cleanup also runs after each run and when the repository opens. To see every step with a screenshot, have the journey command write evidence to the folder Threadline gives it:
  - `THREADLINE_RUN_DIR` is an empty folder for this run, `THREADLINE_SCREEN` the screen's id, and `THREADLINE_JOURNEYS` the journey names, comma-separated.
  - Write `manifest.json` there: `{"target": "iPhone 16e", "steps": [{"journey": "…", "name": "…", "status": "pass", "detail": "…", "ms": 1200, "screenshot": "step-1.jpg", "tree": "step-1.txt"}]}`. `status` is `pass`, `fail` or `skip`; file names are relative to the folder.
  - To be watched live, rewrite `manifest.json` as you go: the finished `steps`, the step on screen now as `current`, the ones still to come as `pending`, and `live`, an image of the screen you keep overwriting (for example `live.jpg` every half second). When the run ends, set `video` to a recording such as `run.mp4` and drop the rest.
  - For a smooth picture instead of `live`, serve the screen as a stream and name it: `"stream": {"kind": "mjpeg", "url": "http://127.0.0.1:5123/stream"}`. Only `mjpeg` (a multipart JPEG stream, `multipart/x-mixed-replace`) on `127.0.0.1`, `localhost` or `[::1]` is shown. The panel plays it marked **Live** and falls back to `live` if the stream stops.
  - **Simulators and Android devices get video without any of this.** Name the device in `manifest.json` while the run goes: `"device": "<simulator UDID or adb serial>"` (a UDID in `live` or `target` works too). Threadline captures a booted simulator with idb (it must be installed): with ffmpeg on the Mac it encodes idb's raw frames itself for a clean picture at about 10 frames a second, and without ffmpeg it uses `idb video-stream --format h264`, which smears after the screen moves until its next key frame. A connected Android device is captured with `adb exec-out screenrecord`. The panel plays it as video marked **Live**. **Get ready** installs ffmpeg for simulator runs when installing without asking is on. One capture per device is shared, so Run all moves from screen to screen without restarting it; it stops a few seconds after nobody watches. If the device isn't booted, idb is missing or the video can't play, the panel shows `live` as before.
  - `threadline live -- <command>` does the serving for you: it reads JPEG frames the command writes to its output back to back, serves them at a local address it prints, and writes that address to `stream.json` in `THREADLINE_RUN_DIR`, which counts as `stream`. Start it in the background and stop it when your journeys end. For an iOS simulator: `threadline live -- idb video-stream --format mjpeg --fps 30 --udid <udid>`. For Android, turn its H.264 into JPEG frames with ffmpeg: `threadline live -- sh -c 'adb exec-out screenrecord --output-format=h264 - | ffmpeg -loglevel error -i - -f mjpeg -q:v 5 -'`. Threadline's own harness streams its browser pages from Chromium's screencast.
  - A command that writes nothing still works: the run is one pass or fail from its exit code.
  - When the command can't run because something on the Mac isn't ready, say so with `needs`: `"needs": [{"id": "docker", "title": "Docker Desktop is off", "detail": "The MySQL step needs it.", "fix": {"label": "Start Docker", "open_app": "Docker", "confirm": true}}]`. A fix has one of `command` (run from the repository root), `open_app` or `url` (https only). An `id` of `docker`, `simulator`, `emulator`, `idb-companion`, `cli:<name>` or `port:<number>` lets Threadline tell when it's fixed; any other id counts as fixed once its command succeeds. Every fix waits for a click.
- **Run** opens a panel on the right that shows the app moving through the steps live, each one ticking off as it passes or fails, the step on screen now highlighted and kept in view. Each new picture fades in over the last one, so the screen never goes blank between steps or screens. When the run ends the panel plays back the recording, or the step screenshots in order. **Watch it live** or **Watch the replay** under **Runs** opens it again. Drag its left edge to make it wider; Esc closes it.
- **Run all** (top right) runs every screen that has a journey command, one after another in the repository's run queue (the same queue as auto-runs, so only one screen runs at a time). Its menu has **Run failing** (screens whose last run failed) and **Run out-of-date** (not run yet, or changed by a feature since their last run). While it goes the header reads “Running 3 of 17 · Budget · 2 failed so far” with **Stop**, which stops the screen running now and takes the rest off the queue. When it ends a summary lists how many passed and failed, with each failing screen one click from its run and **Run failing again**. Run all is also in ⌘K (**Run all screens**, **Run failing screens**, **Run out-of-date screens**) and in the terminal: `threadline map run --all` (`--failing` or `--out-of-date`; `--wait` prints one line per screen and exits 1 when one failed).
- **See the device bigger.** Under the device in the run panel, **S**, **M**, **L** and **Fit** pick its size (Fit makes it as tall as the panel), or drag the line between the device and the steps (↑ and ↓ move it too when it has focus); the size is remembered for each repository, and the panel's left edge still sets its width. **Focus** (F) makes the device fill the panel's height with the steps folded into a narrow rail of marks; F or Esc brings the steps back. **Pop out** (O) shows it as large as the window allows, with the screen's state and the step it's on underneath; Esc or a click outside closes it. The device keeps its shape at every size, whether it's simulator video, screenshots or a web preview.
- **Any run shows live, whoever started it.** A run started by Run all, an auto-run, `threadline map run`, an automation or a bot shows on its row with a spinner and the step it is on, and the run panel opens on it by itself the first time a run starts while the Map is open. During Run all the panel moves to each screen as the queue reaches it; **Stay on this screen** (or P) keeps it where it is and **Follow the run** goes back to following. If you close the panel it stays closed for the rest of that Run all; **Watch** in the header's “Running · Budget” opens it again. **Run** on a screen that's already running just opens its panel.
- **Get ready before runs.** Before **Run**, **Run all**, **Run failing**, **Run out-of-date** and a feature's **Run screen checks**, Threadline checks what the runs need. When everything is ready they start right away; otherwise a **Get ready** panel above the screens lists each thing with its status: **Ready**, **Starting… 24 s**, **Waits for the rest**, **Asks first**, **Needs you** or **Didn’t come up**.
  - What it checks: what the screens' feature-qa harness reports (`ctl.mjs <map> ready --json`, worked out from the journey command), the programs the journey commands start, what the screen's last failed run pointed at (Docker, the simulator, its control helper, a port, a CLI), and a missing `node_modules` when the command runs npm, npx, pnpm or yarn.
  - Helpers the runs own start by themselves: the simulator, `idb_companion`, and the harness's own services (the local server, Metro, database containers) through `ctl.mjs … prepare`, after the Mac's own items are ready.
  - **Fix the Mac without asking** (Settings → **Before map runs**, per repository, on by default) also starts Docker Desktop, restarts helpers and stops this project's server running from another checkout without a prompt. The panel still shows each item's progress, marks those fixes **Without asking**, and lists **Done so far**; once the runs start, **Fixed on the Mac** above the screens keeps that list until **Dismiss**. Installing new software (`brew install` and the like) still asks unless **Install missing tools without asking** is on (off by default), and a program from another project is never stopped, only named.
  - With the setting off, those fixes ask first: **Start and run** says yes to all of them at once, then everything starts and the runs go. Tick **Don’t ask again** next to it to turn the setting on from there (and the install one too, when an install is being asked).
  - **When something dies during a run.** With the setting on, a single **Run** or a queued run that fails because a helper or a harness service went away (the same failures that pause Run all) shows “Home stopped on the Mac”, gets the Mac ready without asking and runs the screen again, up to twice. If nothing on the Mac is found to fix, the failure stays as it is with its cards.
  - Each item has its own limit (Docker and the simulator 2 minutes, Metro 3, the local server 2, installs 10) and shows how long it has been starting. A start that fails is tried again after 2, 4 and 8 seconds before it counts as **Didn’t come up**. **Try again** starts over, **Run anyway** runs without waiting and **Cancel** stops getting ready.
  - When a server the runs need can't start because another program holds its port, the item names it: “Metro from ~/…/MoneyMinder/nautilus holds 8081”. If that is another checkout of the same project (a worktree or a clone of the same remote), **Stop it and use this checkout** stops it (by itself with the setting on, otherwise asked once with **Start and run**) and this checkout starts its own; anything else is only named. A harness says which port an item serves with `"port"` in `ready --json`.
  - **During Run all** a screen that fails because of the Mac (a `needs` entry, Docker off, the simulator or its helper gone, a refused or dropped connection) pauses the batch instead of failing everything after it. The header says “Paused at Budget · getting the Mac ready”, the run panel “Paused · getting the Mac ready”, and the Get ready panel shows what broke; once it is fixed the screen runs again and the rest go on. A screen that still can't run after two fixes counts **Blocked by the Mac**, the rest carry on, and the summary lists blocked screens apart from failed ones and how many ran again after a fix. **Stop Run all** in the panel stops the batch.
  - A harness can answer `ready --json` with one JSON line: `{"items": [{"id": "backend", "title": "Local server", "detail": "…", "ready": false, "consent": false, "wait": 120, "fix": {"label": "Start", "command": "…"}}]}`. An `id` Threadline knows (`docker`, `simulator`, `idb-companion`, `cli:<name>`, `port:<n>`) gets Threadline's own fix; any other item without a fix is started with the harness's `prepare`; `"fixable": false` means only the person can fix it.
- **When the Mac isn't ready.** If a run, the checks, the preview or the cloud picker fails because of something on this Mac, a card above the output says what and how to fix it, instead of only the error text:
  - Docker Desktop is off → **Start Docker**. Docker isn't installed → **Install with Homebrew** (`brew install --cask docker`) or **Get Docker Desktop**, then start it.
  - The simulator shut down (closing its window does that) → **Start it again**. idb's helper for the simulator (`idb_companion`) stopped → **Start it**.
  - An Android emulator isn't running → start your first AVD, without a window (`-no-window`); its screen shows in the run panel.
  - **Android from nothing.** In Repository setup, **Device for map runs** → **Android** shows what this Mac has (SDK, virtual devices, devices adb sees) and one card for the first thing missing: the SDK's command-line tools (`brew install --cask android-commandlinetools`), `platform-tools` and `emulator` (sdkmanager), a virtual device (an Android 15 Pixel 7 called `threadline_api35`, about 1.5 GB to download) and then starting it. When it says **Runs drive emulator-5554**, map runs get `ANDROID_SERIAL` and adb on the PATH, and the adb starter writes the device into `manifest.json`, so the run plays as video.
  - Checks fail in a folder with a `package.json` and no `node_modules` (a new feature folder has none) → **Install dependencies** runs the install its lockfile asks for, then the checks again.
  - A CLI the run calls isn't installed (`maestro`, `gh`, `glab`, `op`, `doppler`, `adb`, the agent CLIs and others Threadline knows) → **Install** with the command shown, or **How to install**. For one it doesn't know, the card says so and checks again once it's on the PATH.
  - A port another program holds → **Stop** that program (the card names it and its pid).
  - The card shows the command or app before anything runs, and nothing starts, installs or stops without your click. While the fix works it shows progress (“Starting Docker… 12 s”); once the Mac is ready it runs the step again by itself. If you fixed it some other way, **Run again** appears. **Not now** hides the card.
  - **Always start Docker when a run here needs it** (on the Docker card) is kept for the repository in `.threadline/fixes.json`; after that the card starts Docker and runs again without asking.
  - Lines from the feature-qa harness such as `FAIL MySQL(3306)을(를) 준비하지 못함: Docker가 꺼져 있음 — …` are read the same way. When such a line gives only part of its fix, like `ctl.mjs … down`, Threadline completes it from the screen's own journey command (the same script and arguments, with `down` in place of `run <screen>`, from the repository root) and offers **Fix it and run again**. If it can't, the card says the fix was only partly given and shows no command.
- Click a step to see it full size; ← and → move through the run's screenshots and Esc closes.
- Open a failed step and press **Send back to the agent**. It goes, with its screenshot, to the feature that is changing the screen, or starts a new feature.
- **Compare with the last pass** (under **Runs**) puts a finished run next to the last run of the same screen that passed. A step is tagged **Changed** when its result differs, it is new or gone, or more than 1% of its screenshot changed (a pixel counts when a color channel moved by more than 24 of 255, so compression noise doesn't). PNG and JPEG screenshots are compared pixel by pixel; other formats only by their bytes.
- **Edit map** lists the areas and their screens: rename either in place, drag a screen (with its detail screens) to another area or pick one from its menu, and **Merge into…** folds an area into another. Changes save as you make them and are kept when you draft again. **Edit as JSON** edits the file directly.
- **Runs check the code first.** Before **Run** or **Run all**, Threadline fetches quietly (giving up after a few seconds offline) and compares the repository's checkout with its upstream, or with `origin/<default branch>` when it's on that branch or detached. If it's behind, a card says "The code here is 20 commits behind origin/master" instead of running old code. **Update to latest** fast-forwards the branch, or for a detached checkout checks out `origin/<default>` detached, then runs. **Run anyway** runs as it is and isn't asked again until the count changes. With uncommitted changes Threadline never updates the checkout and says so.
  - **With Fix the Mac without asking on** (Settings → **Before map runs**), a clean checkout that is behind moves to the latest code by itself, with no card, and **Fixed on the Mac** lists “Updated to latest · The code was 3 commits behind origin/master”. The card still shows when the setting is off, the tree has uncommitted changes, or the branch can't fast-forward.
  - **Services on old code restart.** The feature-qa harness writes down the commit each service it starts (Metro, the local server) came from. When the checkout moves past it and that service's code changed, `ready --json` reports it as stale and Get ready shows “Started from 4417007; the code is now 4e6671c, 17 files changed.” with **Restart on the latest code**; Metro restarts with a cleared cache (`expo start --clear`). A service the harness didn't start is judged by when it started.
  - **A dev build on old native code is rebuilt.** When native files changed since the installed dev build (`app.json`, `app.config.js`, `ios/`, `android/`, `modules/`, `Podfile.lock`, or a package with native code in `package.json`), Get ready shows **Rebuild and install** and runs `ctl.mjs … build` with its progress in the panel; the harness writes down the commit the build came from. With the setting on, both happen without asking.
  - **What was tested.** The run panel shows “Tested 4e6671c · #215 Category keywords” under the result (with “+ uncommitted changes” when the tree had them), and the Run all summary shows the same line.
- A screen whose journey command names a journey file that isn't there (a run with no steps and a "Cannot find module" or "No such file" error) shows **No journey** instead of failing, and Run all counts it as skipped.
- **The map follows the code.** When new commits reach the main checkout's branch, or a feature's pull request merges, Threadline drafts the screens again and merges the result into `threadline/map.json`. Screens and journeys you wrote stay as they are.
  - A route that wasn't there before becomes a new screen, marked **New**. It joins the area that already holds screens under the same first part of its route (`/products/:id/reviews` goes where `/products` is); otherwise it gets an area named after its route, without a file extension such as `.html`.
  - A route that disappeared is marked **Route gone**, not deleted: **Keep** drops the mark, **Remove from map** takes the screen off.
  - A screen whose files changed is marked **Out of date** until a run passes again. Open it to see which commits (with their ids) or shipped features changed it. **Run out-of-date** in the Run all menu runs these screens too.
  - A note above the screens says "Map updated · 3 changes" with where they came from. **Review** lists each change, **Undo** takes the whole update back (new screens leave, the marks go), and × closes the note.
  - Each update is also written to `threadline/map-changelog.md`, newest first, unless feature docs are off in **Repository setup**.
  - The first time the map follows a repository it only takes note of where the code is; changes count from then on. Each update to a committed `threadline/map.json` is committed on its own as “Update the map”, together with `threadline/map-changelog.md` and `threadline/docs.json` when those are committed too, so it never shows as uncommitted work. Turn it off with **Keep the map up to date** in **Repository setup**.
- **Update journey.** When an out-of-date screen's journey fails, the screen offers **Update journey**. It starts the repository's agent in a new feature ("Update the Cart journey") with the failing steps and output, the commits since the journey last passed with their diff, and the journey in `threadline/map.json`, and asks it to change the journey, not the app. When the agent finishes, the journey runs again in that feature's folder. If it passes, the row says so and the fix waits in that feature for you to ship; if it still fails, the row asks you to review the feature. **Fix broken journeys on their own** in **Repository setup** (off by default, each fix is one agent run) starts this by itself when an out-of-date screen fails.
- **Prototype** turns each screen's last passing run into a click-through prototype: its screenshots, grouped by journey. Every run recaptures it, so it shows the app as it is now. Click the screen (or its dashed hotspot) to go to the next step; ← and → step, **Back** goes where you were, and the list on the left jumps to any screen and journey. Screens without a passing run with screenshots are listed as left out. A step's `hotspot` in `manifest.json` (`{"x": 0.1, "y": 0.4, "w": 0.3, "h": 0.06}`, fractions of the screenshot) marks where it was tapped.
- **Screens link to each other.** When a journey step reports its `route` and the next step's route is another map screen, the step's tap leads there: the frame says "Opens Cart", clicking its hotspot opens that screen, and **Leads to** and **Reached from** under the frame list the screens it connects to. Full addresses such as `http://localhost:5173/cart?x=1` match the route `/cart`, and `:id` or `[id]` in a route match any one part.
- **Export HTML** saves the prototype as one HTML file with every screenshot inside, to open in any browser or send to someone. It follows the system's light or dark mode.

### Backends: the domain map

A repository with no screens still gets a map. Threadline reads the code, without running it, and groups what it finds into **domains**: usually one per folder of routers and the code behind them (`api/orders` and `app/orders` are Orders).

- **Which map shows.** A repository with screens shows the screen map as before. A backend shows the domain map. One with both gets a **Screens / Domains** switch in the Map header, and remembers the one you looked at last.
- **What is read.** Routes of FastAPI and Starlette, Django and Django REST framework, Flask, Express, Fastify, Koa, NestJS, Spring and JAX-RS, Rails, and Go (net/http, chi, gin, echo, gorilla/mux, fiber), with every router prefix above them, so paths are the ones clients call. Tables and their relations from SQLAlchemy, SQLModel, Django models, Prisma, TypeORM, Drizzle, JPA, ActiveRecord and GORM. Tasks, schedules and consumers (Celery and the like), and calls out to other services. An OpenAPI or Swagger file is matched with the code: a route found in both keeps its handler and takes the file's tags, summary and models; an operation with no handler is listed from the file.
- **The map.** Areas hold domain cards: endpoints, tables and files, a meter of how much of the domain its docs cover, and how many commits touched it in the last 30 days. **Changed in 30 days** and **No docs** narrow the cards, the area menu shows one area, and the search field finds a domain by name or folder. Click an area's header to fold it; **Collapse all** folds every area, and what you folded is remembered per repository.
- **How areas are made.** Domains whose names start with the same word (or a longer form of it: `counsel` and `counseling`) share an area. The rest go to a well-known group by a word in their name (Accounts and access, Billing and sales, Inventory and delivery, People, Platform …), and a domain still left over joins the area whose tables it reads, or that reads its tables, clearly more than any other. Only what fits none of these lands in **Other**. Rename or move a domain and your choice is kept.
- **A domain's page** lists its endpoints with search and a method switch (25 at first, then more on request), its tables with a small picture of their relations and which other domains read them, its docs, the rules that cover it, recent commits, collected threads and tests, its jobs and its outside calls. Click an endpoint for its handler's source at the right line, its guards, the models it takes and returns with where they are defined, the docs that mention it, and **Called by**, which fills in once repositories are connected.
- **It follows the code.** After each commit that touches source, the code is read again and a note says what the map took in: new, removed and changed endpoints and tables, with the commit that brought them. New ones are marked on their domain until you close the note. Each update is written to `threadline/map-changelog.md` like the screen map's.
- **Your names stay.** **Rename** on a domain's page changes its name or area and locks it: reading the code again keeps it, and so do merges and splits. **Tidy** asks the agent for better names and groups, merges of folders that are one domain and splits of ones that hold unrelated parts; a clean-up never touches a locked domain.
- **What is saved.** `threadline/domains.json` holds areas, names and folders only, so it stays a few kilobytes on a backend with thousands of endpoints. Endpoints and tables are always read from the code.
- **Search.** ⌘K finds domains by name, endpoints by path and tables by name. From a terminal: `threadline domains`, `threadline domains show <id>`, `threadline domains find <text>` and `threadline endpoint POST /orders/{id}/refund` (the parameter can be called anything).

### Connected repositories

A product is usually several repositories: a backend and the web and mobile apps that call it. Connect them and the map crosses the gap.

- **Connect.** Repository setup → **Connected repositories**. Repositories you have opened in Threadline that seem to belong with this one are suggested with the reason (for example “11 of shop-web’s 12 API calls reach this repository’s endpoints”); press **Connect**, or pick one from the list. Connected repositories form a project, the same one Settings → Projects shows.
- **Called by.** Open an endpoint on the domain map: the panel lists the screens of the connected apps that call it, with repository, file and line. A call no screen reaches is listed as a module.
- **Uses.** Open a screen on a client app's map: it lists the endpoints its code requests, each with its domain. A call no handler answers has a red dot.
- **What a change reaches.** A feature's Ship step and a collected thread show **Reaches other repositories** when the change removes, moves or changes an endpoint (its request model, response model or guard), with the screens that call it today, and when a client change adds a call that no backend answers. From a terminal: `threadline impact`, `threadline impact <branch>` or `threadline impact main..HEAD`; it exits 1 when a screen or module is reached, so it can gate a push.
- **How it reads.** Nothing is run. Calls are found by their shape (`fetch`, axios and ky instances, RTK Query, SWR, generated OpenAPI clients, XHR) in JavaScript and TypeScript, base URLs come from constants and env files, and `/users/${id}` meets `/users/{user_id}`. A URL built at run time is not seen.

## Releases

Threadline runs your own build and deploy commands. It never hosts your app.

- **Repository setup → Environments**: a build command that runs once per release, then one entry per environment with a name, a kind (**Staging**, **Production** or **Branch preview**), a deploy command, the address it answers on, and an optional health check. They are saved in `threadline/config.json` under `deploy`.
- Every command runs from a clean copy of the release's commit (a folder under `.threadline/releases/`) and gets:
  - `THREADLINE_ENV`: the environment's name, and `THREADLINE_BASE_URL`: its address. In a branch preview's address, `{branch}` becomes the branch name, for example `https://{branch}.preview.example.com`.
  - `THREADLINE_REF`: the commit, `THREADLINE_BRANCH`: the branch it came from, `THREADLINE_RELEASE`: the release number, and `THREADLINE_REPO`: your repository's folder.
- A deploy command may leave a server running, for example `nohup python3 -m http.server 8080 &`. The step ends when the command exits.
- The health check is retried for about 30 seconds until it succeeds, for example `curl -fsS "$THREADLINE_BASE_URL"`.
- **Releases → New release** drafts a release note from the threads of the features shipped since the last release: what each one is, its decisions, its Done-when items and its checks. Edit it, then **Start release**. The note can be edited later too.
- A release builds the last commit on the main checkout's branch, deploys it to each staging environment, runs the health check and a **smoke run**, then waits. **Promote to production** asks once, then deploys to production with its own health check and smoke run.
- The **smoke run** runs each map screen's journey commands from your repository, with `THREADLINE_BASE_URL` pointing at the environment. Journey commands should open that address when it is set. The evidence is kept with the screen's runs on the **Map**.
- Each step shows its log as it runs. **Cancel release** stops the running step.
- **Preview a branch** builds a branch and deploys it to the branch preview environment.
- **History** lists every release with where it went. **Roll back to this** deploys an earlier release's commit to production again, after a confirmation, and records it as a new release. The environment cards show what is live on each one.

### Screen checks on a feature

- **Build** progress shows **Screens this changed**: each map screen the feature touches (its files, a journey it adds or changes in its copy of `threadline/map.json`, or a screen it adds) with **Before**, the newest run on the repository, next to **After**, the feature's newest run, and the journeys it **Added** or **Updated** with their latest result. **Show on map** opens that screen on the Map and **Screen page** its screen page. The spec rail shows the feature's latest result next to each screen.
- Each time the feature's screens are captured, Threadline compares every screenshot with the same screen's newest capture on the repository and boxes what changed. Changed screens come first with how much changed (“9% changed”), screens the feature adds say **New screen**, and screens that look the same are summed up in one line. **Compare** opens the two captures side by side (**1**), with a divider to swipe (**2**) or with the changed areas lit up (**3**); ↑ and ↓ move between steps. On the Map, a card an open feature changed shows the feature and how much changed, and opens the same view. The Checks tab lists the same screens with thumbnails. Screens are captured as soon as a build finishes; with **Screen checks after each build** turned off (Repository setup), Build says so and offers to turn it back on.
- **Run screen checks** runs their journeys, as the feature has them, in the feature's own folder, so you see the feature's version of each screen, step by step with screenshots. Open a failed step to send it back to the agent.
- Runs wait in one queue per repository and go one screen at a time. What runs now and what waits shows on the Checks step and on the map: **Stop** ends the run on screen now (it's kept as stopped and doesn't count as a failure), **Remove** takes a waiting one off.
- The chat keeps one line per screen with its latest result and how many times it ran, so running checks again doesn't fill the chat.
- **Repository setup → Screen checks after each build** (on by default) queues these runs on its own every time the agent finishes building: one at a time, never twice for the same feature, and not while the Mac is under heavy memory pressure. When something the runs need is missing, like a booted simulator or Docker, the **Get ready** card asks to fix it instead of the runs failing. If a screen fails, Ship shows a warning and the ready-to-merge list marks it, but you can still ship.
- **Release notes** at the top of Releases drafts notes from what shipped since the newest tag (type another tag to start from it): shipped features, collected work that landed and other commits, grouped as Added, Changed and Fixed in the style your `CHANGELOG.md` already uses. Edit the text, then **Add to CHANGELOG.md** puts it under Unreleased; commit it yourself. In a terminal: `threadline release-notes --since v1.2.0`, and `--write` to put it in the file.

## Rules

- **Rules** in the sidebar shows what your agents are told in this repository, by layer: **Global** (your own `~/.claude` and `~/.codex` on this Mac), **Team** (committed files such as `AGENTS.md` and `.claude/CLAUDE.md`), **Personal** (`CLAUDE.local.md`), then **Skills**, **Subagents** and **Commands**. Each row has the file's key rules, where it applies and when it changed. Documents the files point to are folded under their layer.
- Click a row to read the file, with its layer, what it points to and what points to it beside it. **Summarise** asks the agent for a short summary; nothing else on this page uses an agent.
- A rule file may point outside the repository, for example to a notes vault. Threadline asks once per folder (**Allow reading** or **Not this folder**) and keeps the answer on this Mac; **Outside the repository** at the bottom lists what is read and lets you stop. Folders and files that look like secrets (`_secrets`, `.env`, keys) are never read and are listed there.
- Cards at the top need an answer: two files that tell agents opposite things, the same rule stated twice, or a pointer to a file that isn't there. **Point to …** rewrites the pointer in the file; **Settle in a feature** starts a feature with the lines quoted; **Dismiss** hides the card on this Mac.
- A repository with no instructions of its own offers **Draft AGENTS.md**: an agent reads the code for its commands, layout and conventions, and the draft shows on Docs to accept.
- Map areas, docs and a feature's spec show **Rules that apply here**: files scoped to the place first, the ones that apply everywhere counted.
- **Corrections you keep giving**: when you tell agents the same thing more than once ("don't add comments", "I said no comments", "why did you add comments again?"), in a feature's chat or in a session Threadline collected, a card groups them with the quotes and a 6-week trend. If a rule file already says it, the card points there and offers **Enforce**; otherwise it shows the line it would add to `AGENTS.md` (or your `CLAUDE.local.md` with **Personal**) as a diff, and **Add to AGENTS.md** writes it. **Name with agent** asks the agent for a better wording; nothing else here uses an agent.
- **Enforce** next to a key rule (on the rule's page, or on a correction card) turns it into a check: a pattern added lines may not have (with the files it applies to), a pattern commit messages may not have (such as an AI co-author trailer), branches nobody commits on, files that must change together, the most comments added code may have, or a command that must pass. Checks are kept in `threadline/checks.json`, so the team and CI get them. **Enforced rules** lists each with where it runs, when it last blocked and how often you corrected agents about it.
- **Install hooks** adds a few lines to the repository's pre-commit, commit-msg and pre-push hooks (husky's scripts in `.husky/` when it uses husky), next to what is already there; **Remove hooks** takes out only those lines. A commit that breaks a rule stops with one line naming the rule and its file. To let it through once, run the same command with `THREADLINE_OVERRIDE=<check id>`; it is logged, and agents can't do it. Threadline's own **Ship** runs the checks too, and CI can with `threadline check-rules --from origin/main`.
- **Context for agents** at the bottom: `threadline context <area>` (and the MCP tool `get_context`) gives an agent the rules, docs, recent changes and open work for one place. The switch adds a session-start hook for Claude Code and Codex so a session started in this repository is told so in three lines. It is off until you turn it on. See [agents.md](agents.md).

## Decisions

- **Decisions** in the sidebar is the repository's decision records as a timeline, newest first, grouped by month: number, title, area, status (**Accepted**, **Proposed**, **Superseded**, **Deprecated**) and date. Search finds words in titles and text; the status tabs and the area menu narrow it. A record opens in place with its context, decision, consequences and what it replaces or is replaced by; **Mark deprecated** and **Open in Docs** are there too.
- **Caught in your work** at the top lists decisions said along the way: “let's go with…”, “we decided…”, “Decision: …” (and the same in Korean) in a feature's chat or a collected session, an answer to a spec question that offered options, or a pull request's description. Each is a draft with a short title (for a spec answer, what was chosen; the question goes in front only when the answer is a word or two), its context (the question or message before it), the decision, the consequences when the words give a reason, the date and the area of the files involved. **Edit** changes any of it, **Replaces** picks the record it supersedes, **Keep as a decision** writes it, and **Dismiss** hides it on this Mac. Nothing is written until you keep one. The feature's spec rail and the thread's page list the drafts caught there with **Review**.
- Records follow the repository's own convention: adr-tools (`.adr-dir`, `doc/adr/0001-…md` with a Status section), log4brains (`.log4brains.yml`, dated file names, `- Status:` lines) or an existing `docs/adr` or `docs/decisions` folder, numbered after the last one. Without any, they go into `docs/decisions/0001-title.md` with front matter. With the record kept on this Mac they go there instead. The record a new one replaces is marked superseded in its own style.
- Agents get the decisions of the area they ask about in `threadline context` and `get_context`, accepted ones first.

## Docs

- **Docs** in the sidebar lists the repository's Markdown: README files, Markdown at the root, everything under `docs/` and `threadline/map-changelog.md`. They are grouped by kind: **Product** (feature docs, specs, decisions), **Design**, **Engineering** (architecture, runbooks, the README) and **Changelog**. The tree on the left is the map's areas and screens: pick a screen to see only its docs, such as the shipped features' docs that list it. Each screen shows how many docs it has; screens with none are dimmed, and **Hide empty screens** at the bottom of the tree leaves only the ones with something in them. A screen with no docs says so, with **Show all docs** and **File a doc here…**, which puts one of the docs not under a screen under it; a filter that leaves nothing says why ("Nothing changed in 7 days") with **Clear filters**. A doc Threadline can't place is under **Unsorted**; **File under…** gives it a kind or a screen, saved in `threadline/config.json` for the team. With an app folder in **Repository setup**, nested docs come from that folder only; paths to leave out are left out here too. Test folders (`fixtures/`, `__fixtures__/`, `testdata/`, `e2e/`, `__tests__/`, `__mocks__/`, `__snapshots__/`) are skipped, so a sample app's README never shows as yours; **Paths Docs leaves out** under **Docs** in Repository setup (`docs_ignore` in `threadline/config.json`) adds more, and `!e2e` brings a skipped folder back. A filter or screen that hides the open doc opens the first doc left, or none.
- Pick a doc to read it rendered, with tables, coloured code, images next to the doc and links. A link to another doc opens it here; a link to a heading scrolls to it.
- Search (⌘F) looks through titles and text. Pick a result to open the doc with the matches marked.
- An agent can read what a shipped feature changed (it can't edit files) and draft doc changes. Pick the feature under **Draft from a shipped feature** and press **Draft doc changes**, or turn on **Draft doc changes after each ship** under **Docs** in **Repository setup** to do it on every ship. It's off by default because each draft is one agent run.
- Drafted changes show under **To review**, and on the doc as green additions and red removals. You get a notification if Threadline isn't in front.
  - **Accept** writes the change into a feature called "Update docs for FEAT-n". Open it and ship it like any feature. Later changes from the same feature go into the same docs feature until it ships.
  - **Edit** lets you change the proposed text first; the preview follows as you type and your edits are kept if you leave. **Accept edited** writes your version.
  - **Dismiss** hides the change. **Undo** brings it back for 10 seconds.
  - If the doc changed after the draft, accepting is blocked so your newer edits aren't lost. **Draft again** drafts from the current text.
  - **Stop** ends a draft in progress; **Draft again** retries one that failed or stopped.
  - Each draft is listed under **Agents** with its time and cost, and counts toward spend.
- **Health n** at the start of the strip scores the docs out of 100 and opens the health view: coverage per area (an overview, a reference and a how-to), freshness, links, copies and orphans, then each area's gaps with **Draft this**, the docs check, broken links and docs nothing links to. **Purpose** in the nav groups docs as tutorials, how-to guides, reference and explanation.
- **Generated** pages under `threadline/reference/` (API, database, environment variables, command line) are written from the code and rewritten when it moves. Write your own notes above or below the generated markers; they stay.
- **Wiki** (the last tab above the list) is written from the code: an architecture overview, a **Tour of the code** to read in order, and a page per backend domain or map area with its entry points, main flow, data, links to other areas, tests and docs, with diagrams. The pages follow the code when it moves. A page becomes a file in `threadline/wiki/` once you accept text for it; until then it is kept in the app and nothing is added to the repository. **Draft the text** asks an agent for the prose above the tables; you review it like any doc change and it is saved when you accept. Your own text outside the markers stays, and prose that names code as `path:10-20` is flagged when that code changes. A link to a code file opens the code at that line.
- **Ask** (at the end of the strip, or **Ask the docs…** in ⌘K) answers a question from the repository's docs, rules, decisions and code. The passages are found on this Mac and the agent writes the answer from them only; each numbered source opens the doc at its heading or the code at its line. When nothing answers it, it says so. **Save as a how-to** drafts a page from the answer for you to review. In a terminal: `threadline docs ask "how are refunds limited?"` (add `--passages` to skip the agent).
- **Edit a doc in place**: click into its text (or press **Edit** beside its path) and type, as in Notion. `/` opens the blocks: text, headings, to-do, bulleted and numbered lists, toggle, quote, callout, divider, code, table, image and a link to another doc. Markdown shortcuts work too (`# `, `- `, `[] `, `> `, ```` ``` ````). Select text for bold, italic, strikethrough, code and link (⌘B, ⌘I, ⌘E, ⌘K). The handle left of a block drags it, duplicates it, deletes it or turns it into another block. Inside a table, **Add row** and **Add column** appear above it. ⌘Z undoes. **Esc** or **Done** goes back to reading.
  - Changes are saved to the Markdown file about a second after you stop typing; **Saved** shows above the text. They are changes in the working tree like any other edit, so they show in a feature's changes or in your editor, and committing them is yours.
  - Only what you changed is rewritten. Blocks you didn't touch keep their exact bytes, so the diff is the lines you edited.
  - Sections Threadline generates (between the `threadline:generated` markers) are shown with a **Generated** tag and can't be typed into or deleted here. Markdown the editor has no block for, such as raw HTML, is kept as written and shown.
  - To-do boxes can be ticked while reading.
  - If the app closes before a change was saved, the doc offers **Restore them** next time. If the file changed on disk while you were editing, nothing is overwritten: pick **Use the file’s version** or **Keep mine**.
- **New page** (top right) makes a Markdown doc in the repository (you pick the file name) or a page in Notion under a page or database you already read here, and opens it ready to type. On a repository doc, **Move to Notion** makes a Notion page from it and removes the file from the working tree (Git still has it). On a Notion page, **Copy into repo** writes its text as a Markdown file; the two are separate from then on.
- **Export site** (⋯ at the top right) writes the docs, the generated reference and the wiki as a static site for Starlight, Docusaurus or MkDocs into a folder you choose, with a sidebar made from what each page is for. The dialog previews the pages first. Then run the commands it shows in that folder (`npm install` and `npm run dev`, or `pip install -r requirements.txt` and `mkdocs serve`), or open `preview.html`. Threadline doesn't build or deploy it. In a terminal: `threadline docs export ../site --tool mkdocs`.
- **Pinned to code** in **About this doc** pins a paragraph to the function or lines it describes; Threadline suggests pins from the code it names. When that code changes, the paragraph shows the change beside it with **Still true** and **Draft rewrite**.
- **Docs check** runs the same checks anywhere:

      threadline docs check            # every doc; exit 1 on errors
      threadline docs check FEAT-3     # only what a feature's change touches
      threadline docs check --strict   # style warnings fail too

  It reports stale pinned paragraphs, broken links and heading anchors, references to files and symbols that are gone, and the team's style from `docs_style` in `threadline/config.json`:

      "docs_style": { "terms": { "e-mail": "email" }, "banned": ["simply"], "heading_case": "sentence", "level": "warning" }

  Before every push, add it to `.git/hooks/pre-push` (`threadline docs check || exit 1`). In CI, run it on a machine with Threadline installed; the output is one line per finding (`path:line  level  rule  message`) and a count. The Ship step of a feature shows the same check for its change.

### Confluence

Your team's Confluence pages open here the way Confluence shows them, next to the repository's own docs and Notion. Confluence Cloud only; Data Center and Server are not supported yet.

**Connect once** in **Settings → Confluence** (the **Connect Confluence** line in the Docs strip goes there):

1. Open [id.atlassian.com/manage-profile/security/api-tokens](https://id.atlassian.com/manage-profile/security/api-tokens) → **Create API token**. A classic token (no scopes) is the simplest; a token with scopes works too and is sent through Atlassian's gateway.
2. Copy the token. Atlassian shows it once.
3. Press **Connect** in Threadline, enter your site (`acme.atlassian.net`, or paste a link to any page of it), the email you sign in to Atlassian with, and the token. Threadline checks them with Confluence and keeps them in the macOS keychain, never in the repository, the app data or a log. You see exactly what your own account sees.

**Sign in with an OAuth app instead** is for teams that prefer the browser sign-in. Atlassian's OAuth 2.0 (3LO) token step needs the client secret, so Threadline ships none. In the [developer console](https://developer.atlassian.com/console/myapps/) create an **OAuth 2.0 integration**, add the **Confluence API** with the granular scopes for pages, spaces, comments, attachments, users and hierarchy plus `search:confluence`, set the callback URL the card shows (`http://localhost:53117/callback`), and paste its client ID and secret once. The first Confluence site the sign-in allows is used. **Disconnect** removes the token and that secret.

**Pick what a repository reads** on **Settings → Confluence → Add spaces or pages**: a whole space, or a page with the pages below it. Type words to find a page, or CQL such as `space = ENG and label = runbook`. The pages are read through Confluence's v2 API and kept on this Mac only.

**Read.** The picked spaces and pages sit in the Docs left nav as a tree, under the site's name. A page shows its space and the pages above it, the last editor, the version and its labels, then the page itself: panels, expands, status lozenges, task lists, decisions, tables with merged and shaded cells, code, mentions, dates, columns, attached pictures and files, the contents list and child pages, Jira issues as chips. Links to pages that are read here open here. A macro Threadline can't draw keeps its place with **Open in Confluence**. The pages join search, areas, the health score, `threadline context` and Ask as Markdown.

**Write.** **Edit** opens the page in the block editor. Panels, expands, task lists and tables are edited in place; macros stay as locked blocks and layouts, attachments and decisions are kept whole, so nothing Confluence holds is lost on the way through. Nothing is sent while you type. **Save to Confluence** writes the next version and shows **Saved to Confluence · v12**. If someone saved a newer version first, you see both texts and pick **Save mine**, **Take their version** or **Keep editing**; nothing is written over theirs silently. An edit you didn't save is kept on this Mac and offered again when you come back. **New page below** makes a page under the open one, **Copy into the repo** writes the page to `docs/` as Markdown, and **Copy to Confluence** on a repository doc makes a Confluence page from it.

**Comments.** Below a page, **Comments** shows what was said under the page and on pieces of its text, with replies. **Reply**, **Resolve** (for comments on text) and **Add a comment** post to Confluence under your name, one click each. Resolved comments wait behind **Show resolved**.

**Sync Confluence** in the Docs ⋯ menu (or **Sync now** in Settings) reads again only the pages whose version moved; Docs also syncs when it opens and the last read is older than half an hour. When Confluence asks to slow down, a short wait is sat out and a long one is shown with the seconds; a token turned down and a page that is gone each get one card with the fix.

From a terminal or another agent:

    threadline confluence status                 # the site, what is read at which version, what needs you
    threadline confluence search runbook         # spaces and pages; CQL works too: "space = ENG and label = runbook"
    threadline confluence read <doc path | page id | link | title>
    threadline confluence publish docs/guide.md --parent Runbooks            # the plan, nothing written
    threadline confluence publish docs/guide.md --parent Runbooks --confirm  # a new page under Runbooks
    threadline confluence publish docs/guide.md --to "Team guide" --confirm  # the next version of that page

`status`, `search` and `read` never write. `publish` writes only with `--confirm` (the MCP tools `confluence_publish` and `confluence_comment` only with `confirm: true`) and never over a page that has a newer version in Confluence than the one read here: sync, look, then publish again.

### Notion

Your team's Notion pages can be docs here, next to the repository's own.

**Connect once** in **Settings → Notion** (**Repository setup** and the Notion line in Docs link to it). **Connect** offers two ways:

- **Paste an integration token** is quickest when you can create an internal integration in the workspace. Only workspace owners can.
- **Sign in in the browser** is for workspaces where you can't create internal integrations. It uses a public integration (an OAuth client) of your own, and you tick the pages to share on Notion's own screen.

With a token:

1. In Notion open [notion.so/profile/integrations](https://www.notion.so/profile/integrations) → **New integration** → type **Internal**, pick the workspace. You need to be a workspace owner.
2. Under **Capabilities** tick **Read content**, **Update content** and **Insert content**. Read comments is optional.
3. Copy the **Internal Integration Secret** (it starts with `ntn_`), press **Connect** in Threadline and paste it. Threadline checks it with Notion and keeps it in the macOS keychain. It is never written to the repository, the app data or a log.
4. In Notion, on every page or database you want to use: **•••** → **Connections** → add the integration. Sub-pages come along. Then **Check again** in Threadline; the row says how many pages and databases it can see, and **Show** lists them.

**Sign in in the browser**: Notion's sign-in has no PKCE and its token step needs the client secret, so Threadline can't ship a one-click sign-in without shipping a secret, and it ships none. Create a **Public** integration of your own, add the redirect URL the card shows (`http://localhost:53117/callback`), and paste its OAuth client ID and secret once; they go to the keychain. **Disconnect** removes the token and that secret.

**Connected, then choose what to read.** Connecting reads nothing by itself: a workspace can hold pages you would not hand to an agent. The card says **Nothing is read into Docs yet** with **Choose what to read**, and Docs shows the same button on a card (**Notion is connected · 25 pages and 7 databases shared**), so there is no Settings trip. The chooser lists what is shared as a tree, nested as in Notion (pages inside columns and toggles under their page; a database with its row count, its rows not listed one by one), all ticked the first time. Untick what should stay out, or use **Select all shared** and the search, then **Read 24 pages**. Only what is ticked is read into Docs and shown to agents; a page left out is not fetched even when it sits under a ticked page. When nothing is shared yet the card says how to share a page, and **Check again** counts again.

Docs itself counts the Notion pages in its strip and keeps one line about Notion in its ⋯ menu, **Notion · N pages · Synced …**, with **Sync now** under it; clicking the line opens these settings.

**Read pages as docs**, per repository, on **Settings → Notion**:

- **Choose pages** opens the same chooser, ticked as things are read now; the ✕ on a source stops reading it. Sub-pages come along with a ticked page, three levels down and wherever they sit in it (columns, toggles, synced blocks) or are pointed at from it (link blocks, page mentions, links to Notion pages in the text); a database brings its rows (each row becomes a doc, with its properties as front matter).
- Pages become Markdown: headings, nested lists, to-dos, code, tables, callouts (a quote that starts with the icon), toggles, images as links. They are kept on this Mac only. Switch on **Keep these pages in the repository** to write them to `threadline/notion/` so they can be committed.
- A page opens the way it looks in Notion: cover, icon and title, toggles that open and close, callouts with their icon and colour, to-dos, nested lists, quotes, code with a copy button, tables, images, bookmarks and files as cards, columns, sub-pages as links. Threadline keeps each page's blocks beside the Markdown copy for this. A copy you changed here reads from its Markdown until the two are settled.
- A **database** opens as a table: its properties are the columns, a column header sorts, the filter box and a clicked tag narrow the rows, and **Board** groups them by status. A row opens as a page with its properties under the title.
- A page found under a picked page and not read is listed under the sources with the reason (left out when you chose, not shared with the integration, something Notion won't hand to an integration such as a linked view of a database, too many levels down, the 300-page limit, in the trash). None of these stops the sync of the rest. A sync that does stop (no connection, a wait Notion asks for) shows its card in Docs with what it was reading and is tried again the next time Docs opens. Its link in the page says the same on hover, and `threadline notion status` prints the list.
- The automatic sync asks Notion for each page's edit time and reads only what changed. **Sync now** walks every picked page again, which also finds a sub-page added under a page whose edit time didn't move.
- The pages sit in a **Notion · workspace section at the top of the docs list**, which folds from its header; **Notion N** in the strip opens it. They are nested as in Notion (workspace → pages → sub-pages → databases → rows); the breadcrumbs above a page lead back up.
- **Edit a page here and it changes in Notion.** Click into a page's text and type, with the same editor as a repository doc (`/` for blocks, the toolbar, the block handle). Threadline keeps each edit on this Mac at once and sends Notion only the blocks that changed, so the rest of the page and its comments are left alone. The line above the page says **Syncing to Notion…**, then **Synced to Notion · just now**. To-do boxes can be ticked while reading.
  - If Notion can't be reached or asks to slow down, the edit waits (**Waiting to sync to Notion**) and is tried again by itself; **Try again** sends it now.
  - If the integration may only read, a card says so: in Notion open the integration's settings → **Capabilities**, tick **Update content** and **Insert content**, then **Try again**.
  - If a teammate edited the page in Notion in the meantime, nothing is overwritten. **Changed in Notion** → **See the difference** shows both; **Take their version** drops your edit, **Keep mine** sends it.
  - Columns, bookmarks, embeds, databases and sub-pages show as they do in Notion and can be moved with the handle, but are edited in Notion. Sub-pages and databases are never deleted from here.
  - Notion can't move a block or put one before a page's first block. Threadline writes such a block again together with the ones after it, so comments on those blocks are lost; edits anywhere else keep them.
- They are docs like any other: sorted by type and purpose, linked to areas through the code they name in backticks, counted in the health score, found by search and ⌘K, part of `threadline context`, and marked **May be out of date** when the code they point at changed after they were read. **Open in Notion** is on the doc.
- **Sync Confluence** in the Docs ⋯ menu (or **Sync now** in Settings) reads again only the pages whose edit time in Notion moved. Opening Docs does the same by itself when the last read is more than 30 minutes old. Notion cuts edit times to the minute, so a page read within two minutes of an edit is read once more next time. A copy you changed here is never replaced by a sync.
- When something stops it, one card says what to do: **Connect Notion first**, a page that **isn't shared with the integration** (add it under Connections, then **Try again**), **Notion asked to slow down** (short waits are sat out; a longer one shows the seconds), or **Notion turned the saved token down** (**Reconnect** and paste a new one). Pages already read stay.

**Publish docs to the team**, per repository, under **Publish to Notion** on the same page:

- Each kind has its own switch and destination: **Docs**, **Generated reference**, **Decisions**, **Reports** (this week's report) and **Wiki**. Everything is off until you switch it on; switching on asks for a page (docs become its sub-pages) or a database (docs become its rows).
- **Review and publish** shows the plan and writes nothing: each doc with **Create**, **Update**, **Unchanged** or **Skip**, how many blocks it is, where it goes and about how many requests it takes. **Publish n pages** is the only thing that writes.
- Markdown becomes Notion blocks: headings, lists, to-dos, code (Mermaid stays a code block, which Notion draws), tables, quotes, callouts, toggles (`<details>`), images that are on the web. Links to files in the repository and images that aren't on the web become plain text. Long docs are sent in several requests within Notion's limits.
- A page Threadline created is **edited in place**: its link and its place in Notion stay, and only the blocks that differ are replaced, so comments on the blocks around a change stay. Comments on a block that is rewritten go with it, as they would in Notion.
- Threadline never writes to a page it did not create. To put a doc into a page that already exists, press **Use an existing page** on that doc in the plan and pick it; its content becomes the doc's.
- **Keep published pages in sync** doesn't write by itself: when a published doc changes, **n updates are waiting** shows with **Review updates**.
- What goes where, and each page's content hash, is kept on this Mac. Nothing about Notion is written into the repository.

**When either side changes**, the doc and **Needs a look** on Settings → Notion say so:

- **Changed in Notion**: a teammate edited a page after you published it, or edited a page you read in while your copy here differs. **See the difference** shows both versions side by side. **Take their version** makes the copy here match Notion; **Keep mine** leaves Notion alone until you **Publish update**; **Open in Notion** goes to the page. A sync never overwrites your copy to decide this for you.
- **Changed here**: the doc changed since it was published or read. **Publish update** opens the plan for that one doc.
- **May be out of date**: the code a page points at changed after it was read, as for any doc. **Draft update** drafts the new text; once you accept it, **Publish update** sends it.
- **The page is gone**: it was deleted in Notion or is no longer shared. Publishing creates it again; **Forget the page** drops the link.

From a terminal or another agent:

    threadline notion status                    # the workspace, what is read, what is published, what needs you
    threadline notion search runbook            # pages and databases shared with the integration
    threadline notion read <doc path | page id | link>
    threadline notion publish --dry-run         # the plan, nothing written
    threadline notion publish docs/guide.md --confirm

`search` and `read` never write. `publish` writes only with `--confirm` (the MCP tool `notion_publish` only with `confirm: true`), only for kinds you switched on, and only to pages Threadline created or you linked.

## Command line and workers

Threadline has a `threadline` command that talks to the same background service as the app. Install it from **Settings → Command line** (it links into `/usr/local/bin`, or `~/.local/bin` when that isn't writable), then run `threadline --help`.

- `threadline status` lists features, with each lead's workers under it: step, agent, state and how long.
- `threadline feature new "<description>"` starts a feature; add `--prompt "<message>"` to approve the spec and start the agent at once.
- `threadline run FEAT-3 "<message>"`, `stop`, `spec approve`, `checks run`, `ship --pr` (or `--merge`), `map run <screen>`, `folder`, `diff`, `terminal list|create|split|read|send|wait|rename|close` do what the app's buttons do.
- `threadline wait FEAT-3 FEAT-4` waits until they finish or one of them asks something; `wait FEAT-3 --checks` waits for its checks and `wait --map <screen>` for a map screen's journeys. `threadline terminal create FEAT-3` starts a shell in the feature folder without the app, and `terminal send <pane> "npm test"` then `terminal wait <pane> --after <end> --text passed` runs a command and waits for its output. Add `--json` to any command for scripts.

Agents in Threadline runs always have the command, with a short guide (`threadline guide`). A lead agent can hand parts of its feature to **workers**: `threadline feature new "API" --parent FEAT-3 --agent codex --prompt "<task>"` makes a worker feature with its own folder and branch, started from the lead's branch, and starts its agent. The lead waits with `threadline wait`, answers questions with `threadline reply`, and brings a worker's changes in with `threadline diff FEAT-4 | git apply`. `--after FEAT-4` makes a worker wait until FEAT-4 is done. At most three agents work at once in a repository (change it in **Settings → This Mac → Agents at once**); further workers wait for a free slot and start by themselves. Workers can start their own workers, up to three levels deep.

Open **Workers · N** at the top of the lead (or **Lead FEAT-3** on a worker) to watch them: one card per worker, nested workers under their own lead, with its agent, state, last reply or question and changed files, and the lead's log below. When a worker asks something with `threadline ask`, its card turns orange; type the answer in the card (or press **Answer …** at the top) and the worker goes on. **Stop all** stops the lead and every worker, and calls off workers still waiting to start.

### Other agents drive Threadline

Claude Code in a terminal, Codex, Cursor and other MCP clients can use Threadline the way you do: list all work and the Done inbox, start a feature from one line, read and edit its spec, answer its questions and approve it, draft and pick designs, start or continue the build, read the thread and the diff, run checks and the map, see screenshots and open a pull request. Open **Settings → AI agents** and press **Connect** next to each agent Threadline found on this Mac. It adds a `threadline` server to that agent's settings (`~/.claude.json`, `~/.codex/config.toml`, `~/.cursor/mcp.json`, Claude Desktop, VS Code, Windsurf, Gemini CLI) without touching anything else in the file, and installs the guide as a skill for Claude Code and Codex. **Disconnect** takes both away. Any other MCP client runs the command shown under the list, or add it yourself: `claude mcp add threadline -- threadline mcp`.

Agents get the full manual from `threadline guide`, the `guide` tool or [For agents](agents.md). `ship` and `merge_pr` do nothing unless the agent passes `confirm: true`, which it's told to do only after you agreed. `threadline help --json` lists every command with its options, and with `--json` errors come back as `{code, message, fix}`.

## Several repositories

- The sidebar lists the repositories you've added, each with how many features are waiting on you.
- Click one to switch; each reopens where you left it.
- **+** adds another (open, clone or sample). Hover a repository and press **×** to take it off the list. Nothing is deleted.
- ⌘K also has **Switch to …** for each repository.
- **All work** at the top of the sidebar (⌘0) lists every feature in every repository, grouped by repository: what's next, who is on it (an agent running, waiting on you, queued or idle), the branch or pull request and the last activity. Filter by **Needs me**, **Running**, **In review** or **Done**; ↑↓ move and Enter opens the feature in its repository. Its count is everything waiting on you, in every repository.
- **Done** collects what finished in the last two weeks, in every repository: builds, design rounds, checks, pull requests opened or merged, CI results and map runs. New ones have a dot until you open them or mark them reviewed. Tick rows (or press X on one) to **Open PRs**, **Ship** the ones ready to ship as pull requests, **Mark reviewed** or **Archive** them; **Mark all reviewed** clears the dots. These marks stay on this Mac.
- **Collected work.** Most work happens outside Threadline: Claude Code or Codex in Orca or a plain terminal. Turn on **Settings → Work outside Threadline** for a repository and those sessions are collected wherever you start them, in the repository or any of its worktrees, with the commits and pull requests they lead to. They are grouped into threads by issue key (`ENG-482` in a branch, commit or pull request title; change the pattern in Settings), else by branch, else by pull request, and listed in All work under the repository, marked **Collected**. **Everything / Threadline / Collected** narrows the list and the find field takes an issue key, `#12` or a branch. Open a thread for its pull requests, its sessions with everything you asked, the folders that changed, a timeline and the commits. **Make it a feature** starts a normal feature from it (spec, design, build), on the thread's open branch and continuing its newest session; ⋯ → **Collected history** on the feature goes back. A session that is working or waiting right now shows in the status row at the bottom of the sidebar and in the Brief. What is stored is listed in Settings (what you typed is kept in full, on this Mac only) and **Delete what was collected** removes it. From a terminal: `threadline threads`, `threadline threads find ENG-482`, `threadline threads show ENG-482`.
- **Write a report.** **Write a report** on All work or the Brief (or ⌘K) turns the record into a report you can paste: **Done**, **In progress** and **Next**, one entry per issue key, feature or collected thread, with what changed in a sentence or two, its pull requests with number and state, and a line of counts (pull requests merged, commits, files, the folders touched). Pick **This week**, **Last week**, **Since last report** (from where the last one you copied ended) or **Custom** days, and one repository or all of them. It is written by rules, with no agent: the sentence comes from the pull request's description, else from what you asked in the session, else from the commit subjects. Threadline's own features and collected work are in the same report, and a thread you made into a feature shows once, as that feature. Collected work that has none of your commits, sessions or open pull requests is left out, so a shared repository reports your week, not the team's. **Next** lists what is still open: pull requests with their checks (failing, running, waiting for a review, ready to merge), branches with no pull request yet, sessions waiting on you and features that need you. **Copy** gives Markdown or plain text, in the app's language. **Template** changes the three headings, groups entries by issue, area or day, lists commits and can include everyone's work; it is kept per repository on this Mac. **Polish wording** asks the repository's agent to reword the sentences, and its version is used only when every heading and entry is still there. **Prepare it every week** writes last week's report at the time you pick (Monday 09:00 unless you change it) and tells you; it is never sent anywhere by itself. From a terminal: `threadline report [last-week | since-last] [--all] [--plain]`, and over MCP `work_report`.
- **Remote checks of your pull requests.** For every open pull request you opened in a repository on GitHub, also the ones opened from another terminal, Threadline reads its CI through the GitHub CLI: every 30 seconds while checks run, every 2 minutes while it is open. The feature or collected thread's row in All work says where it stands (**Checks running · 3/7**, **Checks failed: unit, lint**, **Checks passed · needs review**, **Ready to merge · approved**), and you get a notification when checks fail or it becomes ready to merge, the same way as for a feature that needs you (Settings → Notifications turns the kinds off). On a collected thread's page, **Remote checks** lists the failing and running checks and, for a failure, the failing step, the names of the failed tests and the last lines of the job's log with the runner's noise left out. **Send to the session** gets that to whoever can fix it: the feature's agent when Threadline shipped the pull request (the Ship step's **Send to the agent** carries the same log), the agent running in that feature's Threadline terminal when you opened the pull request by hand from its branch, and otherwise the prompt is copied for you to paste. An agent anywhere can pull it itself with `threadline ci <number>` or the MCP tool `pr_checks`, so it fixes from the remote log instead of rerunning the suite. **Settings → Pull request checks** turns watching off per repository and can **merge when checks pass and reviews are satisfied**: off by default, asked once the first time a pull request of yours is ready, with the merge method you pick out of the ones the repository allows. If the GitHub CLI is missing or signed out, a card offers to install it or sign in; repositories on other hosts or without a remote are left alone.
- **Review one by one** on Done (or **Review finished** on All work) shows each finished feature on one page: what was asked, the changes by area with +/−, the screens it changed with **Compare**, a replay of its latest map run, checks and CI, and its pull request. Press J and K to move between features, A to approve (it opens the pull request when the feature is ready to ship, otherwise it marks it reviewed), R to send it back to the agent with a note (Enter sends), and X to select several, then **Approve N**. A feature you sent back comes back to **To review** when the agent finishes.

### Projects: one feature across repositories

- **Group into a project…**, under the repositories in the sidebar, groups the ones you build together, such as an API, its web app and its mobile app. It lists what is in the sidebar and the git repositories in the same folder, so they needn’t be opened first; **Choose a folder…** takes any others. **New feature → Work with other repositories too…** and **Settings → Projects → New project** open the same window, and the pencil on a project changes, renames or ungroups it. The sidebar shows a project's repositories together under its name. A repository belongs to one project at a time.
- **New feature** then lists the project's repositories, all switched on, each with the branch it starts from. Turn off the ones this feature doesn't need; the one you're in is the home and stays on. The **+** beside a project in the sidebar opens the same page. The agent reads every one of them and drafts one spec with a **Shared API** and **Work by repository**; the folders are made when it first starts.
- Later, on a feature's **Build** step, **Add a repo from …** takes another repository of the project into the feature. It gets its own folder on the feature's branch (in that repository's `.threadline/worktrees/`, prepared with its own setup), and the agent works in every folder in the same chat.
- Each repository's row shows its branch, changed files and diffs. **Run checks** runs that repository's own check command in its folder. **Take out** removes it from the feature and leaves its folder and branch.
- **Ship** commits each folder. A local merge merges every repository; a pull request opens one per repository, each linking to the others (a repository with no changes gets none). The numbers beside the repositories are the order they merge in: backends first, then what calls them. **Merge** goes through them in that order and stops at the first that can't be merged; **Merge when checks pass** turns on the next one once the one before has landed, while Threadline is running. **Merge the rest** finishes what was left. Each repository's row shows its pull request's state (checks running, failing, merged), and sending failures to the agent includes the other repositories' failing checks.

### Remote hosts (SSH)

- **Settings → Remote hosts → Add host** takes a host from `~/.ssh/config` or `user@host`. **Test** logs in with your SSH keys and agent and shows the host's system and the agents installed there.
- On the first connect Threadline copies a small helper (its background service) to `~/.threadline/bin` on the host and starts it under your account; a newer build replaces it when nothing is running there. The app reaches it through a socket forwarded by `ssh`.
- **Open repository…** on a connected host opens a repository by its path on the host. It joins the sidebar with the host's name and a dot: green connected, blue connecting or reconnecting, red failed.
- Agents, terminals and checks of a remote repository run on the host, with the repository's variables and secrets (see [Repository setup](#repository-setup): secret values come from this Mac and stay in memory on the host). They keep going if the connection drops; Threadline reconnects by itself (waiting longer after each failed try, up to 30 seconds) and the screens catch up.
- Settings shows each host's state and round-trip time. **Disconnect** stops reconnecting; **Remove** forgets the host. A rejected key or a changed host key stops retrying until you **Connect** again.
- **Open in** on a remote feature offers VS Code and Cursor (through their Remote-SSH) and Terminal (`ssh -t` into the folder).
- The live preview of a remote app works through a port forward: the preview's address on the host is reached on this Mac at `localhost` with the same port when it's free, another one otherwise.
- Files you drop into the chat or the Files explorer are copied to the host (to `~/.threadline/uploads`) before the agent sees them.
- Linux hosts (x86_64 and arm64) get a static build of the service that ships inside the app.
- The `threadline` command is installed next to the service on the host, so agents running there can use it. On this Mac, `threadline … --repo ssh://<host>/<path>` works on a remote repository too.

## Pinned features

- Pin the features you come back to. They show in the sidebar under the repository, on every screen.
- Pin from a feature row in the list (the pin on the right), with **Pin** at the top of a feature, or from ⌘K while a feature is open.
- Drag a pinned feature to reorder, or press ⌥↑ and ⌥↓. Hover one and press **×** to unpin it.
- A dot means the feature is waiting on you. Pins are kept on this Mac for each repository, not in the repository.

## Language

Threadline speaks English and Korean. It follows your Mac's language until you pick one in **Settings → Appearance → Language**. When it's set to Korean, agents reply to you in Korean too, while code, commit messages and pull requests stay in English.

## Staying on top of things

- **Features** opens with what is waiting on you: specs to approve, designs to pick, questions and permission requests from the agent, failed runs or checks, failed CI on a pull request, and features ready to ship. Each row has a button for the next step, and the sidebar shows the count.
- Rows you haven't opened yet have an orange dot. **Mark unread** (on hover) puts the dot back on one you want to come back to.
- **⌘K** jumps to any feature, page or action, including switching between light, dark and system themes.
- Below that, the rest of the features, filtered by Others in progress, Shipped or All.
- On a feature, one stepper (Spec, Design, Build, Checks, Ship) shows every stage, and the Next step line above the panel says what to do now.
- When Threadline isn't the window you're using, it sends a notification when an agent finishes, an automation run ends, asks you something or needs permission to run a command, designs are ready, checks finish, CI fails on a pull request, a pull request is merged or closed, or a feature ships. The Dock icon shows how many features are waiting on you in every repository.
- The menu bar shows the same at a glance: Threadline's mark with the number of features waiting on you. Its menu lists what is waiting, running and failed in every repository (agents in Threadline's terminals and sessions outside it count too), the first five things waiting on you, **New feature…**, **Open Threadline**, **Pause notifications for 1 hour** and **Quit Threadline**. Clicking an item opens it; nothing comes forward by itself. While notifications are paused or quiet hours are on, the number hides (the menu still tells you everything), and features you muted don't count toward it. A pause holds every ping, also to Discord and Slack, and Settings → Notifications → **Pause notifications** shows and ends it. Turn the item off with Settings → Notifications → **Show in the menu bar**. Closing the window quits Threadline, and the item goes with it; agents keep running in the background service.
- Threadline reopens the screen you were on for each repository.

## Your phone

Threadline runs on your phone as a web app served by the Mac, with no account and no server in between.

- **Turn it on:** Settings → Phone → **Phone companion**. The Mac listens on port 7463 on its private-network addresses only (7464 hands out its certificate), never on every interface, and only answers phones on private networks. Nothing listens while it's off.
- **Pair a phone:** pick the Mac's address and press **Pair a phone**. Two QR codes show up.
  1. **Trust this Mac** (once per phone): scan it, download the certificate and install it. On iPhone, install the profile in Settings → General → VPN & Device Management, then turn on **Threadline on this Mac** in Settings → General → About → Certificate Trust Settings. On Android: Settings → Security → Install a certificate → CA certificate. The certificate is this Mac's own and can only vouch for local and private-network addresses; compare its SHA-256 with the one under the QR codes.
  2. **Open and pair:** scan it with the camera. The code works once, for 10 minutes; five wrong tries throw it away. You can also type the code (`ABCD-EFGH`) into the app.
- **Add to Home Screen** (Share → Add to Home Screen) to use it like an app. On iPhone, notifications only work from the Home Screen app, and it keeps its own sign-in, so type the code there if it asks.
- **What the phone can do:** the feature list with each one's state, an inbox of what needs you, a feature's chat (read, reply, answer the agent's questions, allow a refused command once or always, approve the spec, stop the agent), the spec, screen checks with each step's screenshot, and the agents working now with their recent runs. It can't reach files, terminals, accounts or settings. Replies use the same command permission as the Mac's composer, and only repositories already open on the Mac show up, including ones on remote hosts.
- **Notifications:** Settings → **Notifications → Turn on** on the phone. The Mac sends them for the same moments it notifies you (the agent finished or failed, asked something, needs permission; designs ready; checks passed or failed; CI failed; shipped, merged or a pull request closed; doc changes ready; automation runs), follows the Mac's notification switch and per-feature mutes, and **Test notification** in the Mac's settings sends one now. The keys are made on the Mac; messages go through your phone browser's own push service, encrypted for that phone.
- **Language:** the phone uses its own language (English or Korean) for everything it shows, including feature states, errors and notifications, whatever the Mac is set to.
- **Unpair:** **Unpair** next to a phone on the Mac, or **Unpair this phone** in the phone's settings. It disconnects at once.
- **Away from home:** turn on **Through Tailscale** to let phones on your tailnet connect. When Tailscale is running, the Mac shows its tailnet name and a `tailscale serve` command; run it once and pair with the tailnet name, which has a certificate the phone already trusts. Threadline never relays anything itself.

## Automations

**Automations** in the sidebar runs a prompt on a schedule, for chores like a nightly dependency bump or a weekly changelog draft.

- **New automation**: a name, the prompt, when, and the agent and model (empty means the repository's agent and its default model). When is one of:
  - a schedule: every hour, every day, weekdays, every week, every month at a time, or a cron line in this Mac's time zone. **Branch** (optional) is the branch each run starts from.
  - **On push**: new commits on a branch (the default branch unless you name one). Threadline fetches it once a minute; the agent is told which commits came in.
  - **On pull request opened**: each new pull request, only those into **Branch** when you name one. The run starts from the pull request's branch and the agent is told which one it is. Pull requests Threadline opened itself (`thread/…` branches) don't count, and ones already open when you turn it on don't either.
- Each run starts a new feature in its own feature folder from the freshly fetched default branch. The prompt is its approved spec, and the agent is told nobody is watching, so it makes choices instead of asking.
- **When it's done**: open a draft PR, open a PR, or only tell you. **Run checks first** runs the repository's checks before that; if they fail, the run waits for you on its feature instead of opening the pull request. A run that changed nothing just says so.
- **Missed while the Mac was off or asleep**: run once when it wakes (however many times were missed), or skip.
- **Near the plan limit** (90% or more of a 5-hour or weekly limit): wait for the reset, or skip.
- **Agents at once** (under the list, per Mac): scheduled runs wait while that many agents are working. **Run now** starts right away, paused or not.
- **Last runs** lists each run's result with its feature and pull request. You get a notification when a run opens a pull request, finishes, fails or needs you; with no Threadline window open, macOS shows it.
- Schedules run in the background service, so they keep running after you close the window. If the background service wasn't running at the time, the missed-run choice applies when it starts again. To have it start when you log in, turn on **Settings → This Mac → Start the background service at login**; this adds a LaunchAgent to `~/Library/LaunchAgents`, and turning it off removes it.
- The list is saved in `threadline/config.json`, so committing it shares the automations with your team. Whether each one runs is up to each Mac: a new one is on on the Mac that made it, and one that arrives from a teammate stays off until you turn it on with its switch.

## Matching your existing screens

When the repository has a preview command (Repository setup), design options are real pages: the agent builds each option as a temporary page of your app under `/threadline-preview/`, using your actual layout and components with sample data. Threadline starts the app and screenshots every option, so what you compare is how it really renders. The approved option's code becomes the starting point for the build, which then removes the temporary pages. If a page needs a login, use **Sign in to the page…** once.


Options are drawn to fit the app you already have. Threadline finds your UI kit in package.json (and any token files), and the agent reads the closest existing screens before drawing.

- **Design rules**: in Repository setup, list your design system's rule documents (for example `DESIGN-LANGUAGE.md`), even if they live in another repository. Threadline also finds `DESIGN*.md` and `UX-*.md` at the root, in `docs/` and in your UI kit's package. The agent reads them before drawing and follows them over its own taste.
- **Existing screens to match** on the Design step: add screenshots, or capture a page from the running app. If the page needs a login, press **Sign in to the page…** and sign in once in the window that opens; later captures stay signed in.
- After building, the Design step shows **Does the built screen match the design?** Capture the running page next to the approved design, and press **Ask the agent to match the design** to send both with what to fix.

## The design canvas

The Design step shows a round's options side by side: each option at the window size it was drawn for (**Actual size**) or fitted to the column (**Fit**), with a chip for every Done-when item it shows or misses, its pins, and **Pick this**. Once you pick one, it sits next to the screen as it looks now, from the screen's latest map run. **Canvas** switches to the canvas below.

On the canvas, drag or scroll to move, ⌘ + scroll (or + and −) to zoom, and **Fit** (or 0) to see them all; in a narrow window they wrap into rows.

- **Watch it assemble**: while the agent drafts, each option comes together on the canvas as its file is written, layer by layer in document order. The line under an option counts the layers placed and names the one that just landed, and under the canvas each option has its layer list filling in. Only whole pieces are shown, so a half-written tag never reaches the page. Claude Code's options assemble while it is still typing them, before the file is saved; an agent that only reports a file once it is written gets its option revealed layer by layer when the file arrives. With **Reduce motion** on in macOS, layers appear without moving.
- **Replay**: **Replay** on an option (the ▷ on the board, the canvas toolbar, or ⇧R in the editor) plays back how it was made: the build first, then every hand edit. Space plays and pauses, ← and → move one layer or one edit, the scrubber goes anywhere, and 1×, 2× and 4× set the speed. Long thinking pauses are cut short and a burst is spread out, so a build takes a few seconds to watch. A design made before recordings existed, or written in one go, plays in document order and says so.
- **Revise one option**: click an option, then **Talk about it**. Your next message changes only that option, and the agent's new version replaces it. Naming it works too: "make option B's header sticky" or "B안 헤더 고정". Earlier versions stay; pick one from the version list to look at it again.
- **Pins**: turn on **Add pin** and click a spot on an option to leave a numbered comment there. Agents can leave pins too, when they want your eye on something. Resolve a pin when it's done. **Send pins** sends every open pin of the latest round as one message: pins on one option revise that option, pins on several start a new round.

## Editing a design by hand

**Edit** on an option (on the board, on the canvas toolbar, on an open option or on the approved design) opens it in the design editor: layers on the left, the design in the middle, properties on the right. The chat hides while you edit; **All options** goes back.

- **Select**: click a layer on the design or in the list. Shift-click adds to the selection, and a drag that starts outside the selection draws a box and selects what it touches. Esc selects the layer around it, Enter the first layer inside it (or edits its text), Tab the next one beside it. The line under the canvas shows the layers around the selection.
- **Change**: drag a selected layer to move it. In a row, column or grid that means trading places with its neighbours, with a line showing where it lands; a positioned layer moves freely and snaps to the edges and centres around it. Drag a handle to resize (Shift keeps the shape). Arrow keys nudge or swap, ⌘D duplicates, ⌘G groups, ⇧⌘G ungroups, ⌘C / ⌘X / ⌘V copy, cut and paste, Backspace deletes. Double-click text to retype it; Enter keeps it, Esc doesn't.
- **Layers**: open and close, drag to reorder or into another layer, hide, lock (a locked layer can't be clicked on the canvas) and double-click a name to rename it.
- **Properties**: layout, size, spacing, fill, radius, shadow, text and border. Each picker lists your design system's tokens first, then the variables the design itself defines; a picked token is written as `var(--token)`. A value you type is kept as typed and marked **Off-system**, with the closest token one click away. With no design system, values are kept as typed and the panel offers to set one up.
- **Canvas**: scroll to move, pinch or ⌘ + scroll to zoom, ⌘+ and ⌘−, **Fit** (⇧1), actual size (⇧0), and hold Space and drag to pan.
- **Undo**: ⌘Z and ⇧⌘Z, and the **History** tab lists every step to jump to.

Edits save by themselves as a new version of the option (`A.r2.html` next to `A.html`), so the agent's version stays as it was. The versions menu in the editor shows any earlier version and **Restore this version** brings it back as one step you can undo. Every edit is written into the design's own HTML and inline styles; markup you didn't touch is saved exactly as it was. Scripts in a design never run. A move that HTML wouldn't keep, such as a box inside a paragraph, is not made.

**Edits** lists what you changed in plain words (“Button text “Continue to payment” → “Pay now””, “Card side padding 20px → 24px (space-5)”). **Send edits to the agent** sends them as one message with each change's element, before, after and token. While design is open, the agent draws the option's next version and keeps them; once a design is approved, the build applies exactly those changes. The message stays in the chat as a folded note. When you edit a design that was already built, the Design step says **N hand edits are not in code yet** until you send them.

## Designing after you skipped

If you skipped design or already approved one, press **Design again** on the Design step. Design opens again and Build waits. When you approve a new design, your next message to the agent tells it to follow that design.

## Your own mockups

On the Design step, **Add an image** adds a screenshot or a Figma export as an option, which you approve like the agent's options. To have the agent follow a Figma file, paste its link in the direction. When the spec has Done-when items, each option says which of them it shows.

## Starting from an image

To turn a picture into a design you can keep editing, use **Start from an image** on the Design step: paste it (⌘V), drop it, or press **Choose an image…**. A screenshot, a photo of a sketch and an export from another tool all work (PNG, JPEG, WebP or GIF, up to 20 MB). The agent rebuilds what it shows as one HTML design made of real elements, using your design tokens for colors, type, radii and spacing where they are close, and the image's own values where nothing is. Write a direction when you want something changed on the way.

When it is done, the image sits beside the design. **Overlay** (or **O**) puts the image over the design with a slider between the two, which shows where they differ. **Edit this design** opens the result in the design editor; the usual pins, chat revisions and **Approve** work on it too. Pasting another image on the Design step starts another round.

**From an image…** in Designs does the same from anywhere: pick a feature whose spec is approved, or **A new feature**, which is named after the file. A new feature keeps the image, and its Design step offers **Rebuild as a design** once the spec is approved. **Capture as a design** in a feature's Browser pane and under a map screen's screenshot starts from what the app shows now.

The agent has to read the image. If the feature's agent isn't installed, or only reads text, a card says so and offers an installed agent that can, for this design only; the feature's other runs stay on its own agent. An agent you added yourself is taken to read images unless its entry says `images: false`. The image is kept in `.threadline/attachments/`, which is never committed.

## Designs

**Designs** in the sidebar collects every design in this repository, from all features, filed under the map's screens: a design goes under the first screen its feature's spec names, or the screen its changes touched. The tree on the left picks an area's screen; **Any feature**, **All / Open / Shipped** and **Any time / 7 days / 30 days** narrow the gallery. Each card scrubs through its versions. Designs whose feature names no screen are under **Unsorted**, with **File under…**. As in Docs, each screen shows its count, **Hide empty screens** hides the ones with none, and a screen or filter that leaves nothing says so with **Show all designs**, **File a design here…** or **Clear filters**.

**Open screen** opens the screen page: its latest screenshot, its design history, the features that changed it, its journeys, the decisions from those features' specs and the docs filed under it. Specs and the Build step link to the same page.

Open a design to see:

- every version (each design round and which one was approved)
- the feature each version came from
- a side-by-side comparison with your running app

To compare:
1. Start your app.
2. Enter the page's address.
3. Choose **Capture**. Threadline takes a screenshot with Chrome, Chromium, Edge or Brave and keeps it on your machine, not in the repository.

**Ask an agent to match this design** starts a new feature whose goal is to make the screen match.

## Design system

**Designs → Design system** shows the tokens and components Threadline found in your code, with how often each is used. It also lists hard-coded colors that bypass the system. **Ask an agent to fix these** starts a feature that swaps them for the closest tokens.

A repository can have several design systems side by side, called **design sets**: one for the web app and one for mobile, a brand set, a client's theme. The list on the left shows them; the one marked **Default** is what a feature designs with unless it works in another set's app folder or you pick one. **New set** starts another:
- **Fork** an open-source system: Material 3, Carbon, Primer, Fluent 2 or Ant Design.
- **Import** a CSS file with custom properties, or a design tokens JSON file (the W3C format with `$value`, or one Threadline exported).
- **Learn from code**: a set that reads the token files of an app folder and follows them as they change. It is not edited in Threadline; duplicate it to get a copy you can change.
- **Duplicate** a set, or **start blank** and add tokens one by one.

Each set has its own tokens, grouped as colors, type, spacing, radius, shadows and sizes, the values that differ per theme (a set learned from code reads them from `[data-theme="dark"]`, `.dark` and `prefers-color-scheme` blocks), an app folder, and **Component notes** in your own words that agents read before they design. The ⋯ menu renames a set, duplicates it, makes it the default, exports it as JSON and deletes it.

A set Threadline keeps lives in `threadline/design-sets/<set>/` (`tokens.css`, `tokens.json`, and a `NOTICE` with the original license), with the list in `threadline/design-sets/index.json`. Edit it in the token editor: it has a live preview, a contrast check that can darken a color until it passes, a **Base** and per-theme view (a value you change under a theme differs in that theme only), and rows to add and remove tokens. A repository that had one design system in `threadline/design-system/` shows it as a set named after the repository; nothing is moved until you change a set, and then that folder moves into `threadline/design-sets/` as it is.

**Which set a design uses.** The Design step shows **Design set** when there is more than one: pick it before drafting, or change it for the next round from the toolbar. The agent gets that set's token files and notes, is told to use no other, and to write `var(--token)` wherever a token covers a value. In the design editor the property pickers list that set's tokens.

**Switch and compare.** Because a design reads its values from variables, it can be shown under another set without changing its file. In the design editor, **Design sets** under the layers lists every set and theme: pick one (or ⇧S for the next) and the canvas shows the design with that set's values. Variables the other set has no token for keep the value the design was drawn with and are listed under **Set** on the right ("9 tokens have no match in Mobile"), each with the closest token of the same kind one click away, or **Use all suggestions**; the pairings are remembered for every design drawn with the first set. **Compare** (⇧C) shows the design under two or three sets side by side. On the options canvas, **Show as** does the same for every option at once.

Only token values are copied from open-source systems. Logos, icons and component code are not, and forks are not affiliated with the original authors. Your own token files are never rewritten.

## Repository setup

The first time you open a repository, Threadline checks it and fills in what it can. Changes save as you make them; the top bar says **Saving…**, **Saved** or **Not saved** with the reason, and **Close** saves anything still waiting. Closing a first setup keeps what was found, so the repository counts as set up without starting a feature (unless Setup still asks where to keep the record of a repository that isn't yours). If the last change can't be saved, Close asks before dropping it. In a repository with backend code and no screens, the rows that only apps with screens need (app preview, journey command, device, design rules, design system, screen checks, computer use) are left out, and the count at the top is the checks you see.

- **Threadline's record**: where the map, docs index, specs, design system and these settings are kept. By default they are saved in `threadline/` in the repository and shared through git. **Keep on this Mac** moves them to Threadline's own data folder: the repository's tracked files aren't changed and nothing is committed, which suits a company repository (feature folders still go under `.threadline/` in the repository, which Threadline lists in `.git/info/exclude`); **Move into the repository** takes them back. If the repository already has Threadline files committed, you choose whether they stay as committed or are removed in a commit of their own; nothing committed is deleted without that choice. Setup points this out when the remote belongs to someone other than the accounts signed in to the GitHub CLI.
- **Agent**: which installed agent to use by default.
- **Checks**: the command QA runs, for example `npm test` or `cargo test`. It is read from `package.json`, `Cargo.toml`, `go.mod`, `pytest` settings or a `Makefile`.
- **App preview**: how to start your app and where it runs. Used to show and capture screens.
- **Environments**: how releases are built and deployed. See [Releases](#releases).
- **Secrets and environment**: variables for the preview, checks, journey and deploy commands Threadline runs, and for agent runs.
  - **Keychain** keeps a secret value in your macOS login keychain; Threadline never shows it again.
  - **1Password** takes a reference such as `op://Dev/Stripe/secret key`, read with the 1Password CLI each time a command starts. It needs `op` installed and signed in (or the 1Password app's CLI integration, which may ask for Touch ID).
  - **Doppler** takes a reference such as `doppler://shop/dev/STRIPE_KEY` (project, config, name), read with the Doppler CLI each time a command starts. It needs `doppler` installed and logged in.
  - **Plain** keeps a value that isn't secret.
  - **.env files** at the top of the repository can be loaded too. Values whose names look secret (`KEY`, `SECRET`, `TOKEN`, `PASSWORD`, `DSN`, database URLs) are hidden; the lock button marks a name either way.
  - A variable set here replaces the same name from a file.
  - **Agents** on a row gives that variable to agent runs. It starts on for values that aren't secret and off for secrets. If a 1Password or Doppler value can't be read when an agent starts, the run goes on without it.
  - Secret values are masked as `••••••••` in the preview log, check output, deploy logs, the chat (including what agents write) and the terminal (there each character becomes `*`). Masking knows the values Threadline has read, so a secret typed straight into a terminal before Threadline has seen it is not hidden.
  - All of this stays in Threadline's data on this Mac and is not committed.
  - For a repository on a remote host, the settings and `.env` files are on the host, but secret values stay on this Mac: keychain values go to this Mac's keychain, and 1Password and Doppler references are read here with your sign-in. The first time the repository is used after each connect, Threadline hands them to the host's service, which keeps them in memory only (never on the host's disk or keychain) and masks them the same way. A reference this Mac can't read is read on the host instead, if its own `op` or `doppler` can.
- **Journey command**: a ready-made command for the map that already writes `manifest.json` and a screenshot per step. Threadline marks the stacks it finds (web, iOS Simulator, Android, Maestro) and shows the file, where it goes and what it needs. Nothing is written until you press **Add to repository…** and then **Write file**; an existing file is never replaced. Tick **Use it for journeys without a command** to fill those in on the map.
  - **Web (Playwright)** writes `threadline/journeys/web.mjs`, run as `node threadline/journeys/web.mjs`. Install Playwright once (`npm i -D playwright && npx playwright install chromium`). It starts the app with the preview command if nothing answers at the preview address, opens each screen's route, runs the steps you list per journey (`tap`, `fill`, `goto`, `press`, `expect`, or your own code) and stops the app at the end. The box of each tapped element becomes the prototype's hotspot.
  - **iOS Simulator** (`xcrun simctl`, taps through `idb`), **Android** (`adb`) and **Maestro** write a shell script under `threadline/journeys/`. They read the bundle id, package name and URL scheme from `app.json`, the Xcode project or Gradle when they can, and take `THREADLINE_BUNDLE_ID`, `THREADLINE_PACKAGE`, `THREADLINE_APP_ID` and `THREADLINE_SCHEME` otherwise. All three were run on a simulator or emulator. The Maestro script runs `threadline/journeys/maestro/<screen id>.yaml` when it exists (each `takeScreenshot` becomes a step; works with Maestro 1.x and 2.x), and otherwise launches the app, waits for it to settle and takes one screenshot. Set `THREADLINE_DEVICE` (iOS) or `ANDROID_SERIAL` (Android) when more than one is running, and `THREADLINE_STEP_TIMEOUT` (seconds, default 60) to give up on a stuck step.
- **App folder**: when the repository holds more than one app (say `mobile/` and an older `frontend/`), the folder Threadline maps and scans for design, and paths to leave out such as `frontend/**`. Empty means the whole repository.
- **Docs**: whether an agent drafts doc changes after every ship. Off by default, since each draft is one agent run.
- **Feature docs** (on by default): when a feature ships, Threadline writes `docs/features/FEAT-n.md` (or the folder you set) into the feature's commit, without an agent: the title and ship date, what changed (the agent's summary, else the spec), the files, the map screens it touched, the decisions from the spec and the journeys it added, changed or ran. Shipping again rewrites only the part between `<!-- threadline:feature -->` markers, so notes you add around it stay. It also keeps `threadline/map-changelog.md`.
- **Keep the map up to date** (on by default) and **Fix broken journeys on their own** (off by default): see [Map](#map).
- **Commits**: the recipe **Write it for me** follows, with `{id}`, `{title}`, `{summary}` (what the spec says the feature is for, then what the staged files change), `{files}` (the staged files) and `{issue}` (the closing line of a linked issue). Empty uses `{title}`, a blank line and `{summary}`.
- **Branch names**: on, branches are named after the feature, such as `thread/feat-3-coupons-in-cart`; only the title's own Latin words are used and the name stays short, so a title with none, such as a Korean one, gives `thread/feat-3`. Off gives `thread/feat-3` for every feature. A branch that hasn't been pushed is renamed to match at its next commit or ship.
- **Design system**: CSS files that define design tokens, and your components folder.
- **GitHub**: whether pull requests can be opened from here.

Change anything that looks wrong and continue. You can reopen this screen at any time from the gear at the bottom of the sidebar → **Repository setup**.

## What Threadline writes to your repository

| Path | What it is | Committed? |
|---|---|---|
| `threadline/config.json` | The repository setup above, the automations and where unsorted designs and docs were filed, shared with your team | Yes, if you commit it |
| `threadline/specs/FEAT-n.md` | The approved spec, committed on the feature branch when you ship | Yes, with the feature |
| `threadline/designs/<screen>/vN/*.html` | Every design option, one folder per round | Yes, with the feature |
| `threadline/designs/<screen>/vN/*.timeline.json` | How each option was made, for Replay: when the agent had written how much of the file, and each hand edit as a small change to the HTML before it | Yes, with the feature |
| `docs/features/FEAT-n.md` | A short doc of the shipped feature (turn off in Repository setup) | Yes, with the feature |
| `threadline/map.json`, `threadline/map-changelog.md` | The map, updated as the code moves, and the log of those updates | Yes, if you commit them |
| `threadline/domains.json` | A backend's domains: areas, names and the folders of each. Endpoints and tables are read from the code, not saved | Yes, if you commit it |
| Your docs (`README.md`, `docs/**`) | Changed only through an "Update docs" feature you ship | Yes, with that feature |
| `.threadline/worktrees/FEAT-n/` | Each feature's working folder | No. Ignored locally through `.git/info/exclude` |
| `.threadline/attachments/FEAT-n/` | Images pasted into the chat, for the agent to read | No |
| `.threadline/releases/n/` | Each release's record, and its build folder while it runs | No |

Threadline's own history (the threads, runs and check results) lives on your machine in `~/Library/Application Support/dev.threadline/`.

## Keyboard shortcuts

Press **⌘/** in the app to see every shortcut. **Settings → Keyboard shortcuts → Change** lists each command with its keys: click the keys, then press the new ones. A shortcut that is already taken asks whether to replace it; keys macOS or text editing need (⌘Q, ⌘C, Enter…) are refused, and shortcuts outside the Changes view need ⌘, ⌃ or ⌥ so typing never sets them off. Backspace turns a shortcut off, **Reset** puts one back and **Reset all** puts them all back. **VS Code** and **Vim** at the top switch to a ready-made set (for VS Code: ⇧⌘P palette, F7 / ⇧F7 between changes; for Vim: ⌃O back, ⌃P jump to a feature, N / ⇧N between changes); **Default** goes back. Changes are kept in `keybindings.json` in Threadline's data folder. ⌘K shows the keys as they are now.

| Action | Keys |
|---|---|
| Command palette | ⌘K |
| Jump to a feature | ⌘J |
| New feature | ⌘N |
| All work, every repository | ⌘0 |
| All features | ⌘1 |
| Next feature that needs you | ⌥↓ |
| Go back | ⌘[ |
| Settings | ⌘, |
| Next / previous stage tab | ⌘⇧] / ⌘⇧[ |
| Do the feature's next step | ⌘⇧Enter |
| Move through the feature list / open one | ↑↓ or J / K, Enter |
| Show or hide the terminal | ⌃` |
| Switch between chat and terminal | ⌘⇧J |
| Focus the chat (hide or show the stage) | ⌘\\ |
| Next / previous file in Changes | ] / [ |
| Next / previous change | J / K |
| Mark the file as viewed | V |
| Split the terminal right / down | ⌘D / ⇧⌘D |
| Find in / clear the terminal | ⌘F / ⌘K (while the terminal has focus) |
| Open a repository | ⌘O |
| Send a message | Enter |
| Bring back an earlier message | ↑ in an empty message |
| Mention a file | @ |
| Insert a saved prompt | / at the start of a message |
| Find in the chat | ⌘F |
| Start a spec, commit | ⌘Enter |
| Open a file in the feature | ⌘P |
| Save the file | ⌘S |

## Troubleshooting

**macOS asks whether Threadline may access your Desktop or Documents folder.**
Choose **Allow**. Threadline needs it to read repositories stored there. Builds from source are not signed yet, so macOS may ask again after you reinstall.

**"No agent found".**
Threadline looks for `claude` and `codex` using your login shell's `PATH`.
- Check that `claude --version` works in a new terminal window.
- Then quit and reopen Threadline.

**The agent says a command needs approval.**
Turn on **Can run commands** in the agent and model menu next to the send button, or allow the tool from the chat. Codex always runs in its own sandbox: it can write only in the feature's folder, reads only during spec review, and reaches the network only when **Can run commands** is on. When a Codex command fails because it had no network, the chat shows it under **Not allowed yet**; **Allow once** or **Always in this repository** lets the next run reach the network.

**Merge is disabled.**
Your main checkout has uncommitted changes, or it isn't on a branch. Commit or stash them, then try again.

**Something else.**
[Open an issue](https://github.com/GangEunzzang/threadline/issues/new). Include the last lines of `~/Library/Application Support/dev.threadline/daemon.log`.

## Crash reports and privacy

Threadline sends no usage data. When the background service or the app crashes, hits an error, or the window freezes for 5 seconds or more (even if it never recovers or has to reload), a report is kept on this Mac in `~/Library/Application Support/dev.threadline/logs/crashes/` (the last 50).

The star card (**Star on GitHub** in the gear menu) asks GitHub, through your own `gh` sign-in, whether you already starred Threadline. It does so only when the card is about to show, and stars only when you press the button.

**Settings → Privacy → Crash reports** lists them. Each says what it contains (the message, a stack trace, the app version, macOS and chip) and what was removed before you see it: your home folder in paths becomes `~`, and repository names, emails and tokens are replaced. **Show** shows the exact text. **Report** opens a GitHub issue with that text filled in; nothing is sent until you submit it there. **Delete** removes a report.

With `DO_NOT_TRACK` set (to anything but `0` or `false`) in the environment Threadline starts from, **Report** is hidden.
