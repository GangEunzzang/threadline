# Driving Threadline from an agent

Threadline runs coding agents on **features**. Each feature (`FEAT-n`) gets a spec, optional designs, its own git
worktree and branch, an agent that builds it, checks, map runs and finally a pull request. You can drive all of it
from another agent: Claude Code in a terminal, Codex, Cursor, or any MCP client, and from scripts.

This manual is the same text `threadline guide` prints, the MCP server serves as `threadline://guide`, and
Settings → AI agents installs as a skill.

## Connect

**MCP (best for agents).** `threadline mcp` is an MCP server on stdin/stdout. In the app, open
Settings → AI agents and press **Connect** next to each agent; it adds the server to that agent's settings and
installs this guide where it reads skills. Or add it by hand:

    claude mcp add threadline -- threadline mcp            # Claude Code
    codex mcp add threadline -- threadline mcp             # Codex
    # Cursor, Windsurf, Gemini CLI, Claude Desktop: in their MCP settings
    { "mcpServers": { "threadline": { "command": "threadline", "args": ["mcp"] } } }

Use the full path to the command if `threadline` isn't on your PATH (Settings → Command line installs it).

**Command line.** Every MCP tool has a `threadline` command. Add `--json` to any command for one line of
machine-readable output, and `threadline help --json` for the whole command reference.

Both talk to the Threadline background service on this Mac and start it when it isn't running.

## The workflow

1. **Look around.** `all_work` (or `threadline status`) lists every feature by state with `next`, the action that
   moves it on. `done_inbox` lists what finished recently.
2. **Start a feature** from one line: `create_feature` with a description (`threadline feature new "…"`).
   Threadline drafts a spec with acceptance criteria and open questions.
3. **Settle the spec.** `get_feature` shows it. Answer each open question with `answer_spec_question` (ask the
   person when it's their call), fix the rest with `edit_spec`, then `approve_spec`.
4. **Designs (optional).** `draft_designs` asks for a few options; `wait_for` the feature, then `pick_design` with a
   round and key, or `skip: true`.
5. **Build.** `send_message` starts the agent in the feature's folder; later messages continue it. `wait_for`
   returns when it settles or asks something; answer with `reply_to_agent`. `read_thread` shows what it did.
6. **Verify.** `get_changes` and `get_diff` to review, `run_checks` for tests and lint, `run_map` and
   `map_results` for the feature map's journeys, `get_screenshot` for a step's screen. When the Mac isn't ready
   for map runs, `get_ready_status` says what's missing.
7. **Ship.** `ship` with `confirm: true` opens a pull request (`method: "merge"` merges into the base branch).
   `merge_pr` with `confirm: true` merges an open pull request. Only after the person agreed.

`repo` is a path or a name from `list_repos`; it defaults to the repository you run in. `id` is like `FEAT-3`.

## MCP tools

| Tool | What it does | CLI |
|---|---|---|
| `list_repos` | Repositories open in Threadline | — |
| `all_work` | Every feature by state, with `next` | `threadline status` |
| `done_inbox` | What finished in the last two weeks | — |
| `create_feature` | Start a feature from a description; `message` also starts the build; `only` checks out just those folders in a big monorepo; `repos` takes in other repositories, each with its own folder, branch and pull request | `threadline feature new "…" [--only apps/web,packages/ui] [--with ../web,../mobile]` |
| `get_feature` | Spec, questions, designs, checks, files, last reply, pull request | `threadline feature show FEAT-3` |
| `edit_spec` | Replace the spec | — |
| `answer_spec_question` | Answer an open spec question by id | — |
| `approve_spec` | Approve the spec | `threadline spec approve FEAT-3` |
| `draft_designs` | Ask for design options | — |
| `pick_design` | Approve an option, or skip designs | — |
| `send_message` | Start or continue the build | `threadline run FEAT-3 "…"` |
| `reply_to_agent` | Answer what the agent asked | `threadline reply FEAT-3 "…"` |
| `stop` | Stop the agent (`workers: true` also its workers) | `threadline stop FEAT-3` |
| `wait_for` | Wait until features settle or one asks | `threadline wait FEAT-3` |
| `read_thread` | The feature's history | — |
| `get_changes` | Files changed, folder, branch | `threadline folder FEAT-3` |
| `get_diff` | The changes as a diff, or one file | `threadline diff FEAT-3` |
| `run_checks` | Run checks and wait for the result | `threadline checks run FEAT-3` |
| `run_map` | Run one map screen's journeys, or all | `threadline map run <screen>` / `--all` |
| `map_results` | Map health, or a screen's runs step by step | `threadline wait --map <screen>` |
| `get_screenshot` | A screenshot from a map run | — |
| `get_ready_status` | What map runs wait for on this Mac | — |
| `work_threads` | Work collected outside Threadline (agent sessions in other terminals, commits, pull requests), grouped by issue key, branch or pull request; `find` narrows it to an issue key, a pull request number or address, or text | `threadline threads` / `threads find <key>` |
| `list_ports` | Listening TCP ports of the servers features run (port, url, command, pid, who started it, uptime) and ports two features want at once; every repository, or `repo`, or one feature with `id` | `threadline ports [FEAT-3]` / `--all` |
| `find_by_link` | Features and collected threads tied to a pull request or issue address, an issue key or `#12` | `threadline reference find <link>` |
| `start_from_link` | Start a feature from a pull request address (on top of its branch, its text, review comments and failing checks as the spec) or an issue address or key; returns the feature already tied to it unless `new` | `threadline feature from <link>` |
| `references` | Addresses attached to a feature | `threadline reference list FEAT-3` |
| `add_reference` | Attach an address to a feature | `threadline reference add FEAT-3 <url>` |
| `remove_reference` | Detach one | `threadline reference remove FEAT-3 <url>` |
| `search_sessions` | Full-text search over every Claude Code and Codex session of a repository and its worktrees (what was asked, what agents said, tool calls), grouped by session with up to three matching messages each; `role`, `agent`, `since`, `until`, `all_repos`, `cursor` | `threadline search "<words>"` |
| `work_thread` | One collected thread: what was asked in each session, its commits, pull requests, changed folders and timeline | `threadline threads show <key>` |
| `list_domains` | A backend's domain map read from its code: areas of domains with their folders and endpoint, table, doc and recent-commit counts; `find` searches domains by name, endpoints by path and tables by name | `threadline domains`, `threadline domains find <text>` |
| `get_domain` | One domain: endpoints (method, full path, handler file and line, guards, models; 100 a page, narrowed by `find` and `method`), tables with relations, jobs, docs, recent commits and tests | `threadline domains show <id>` |
| `find_endpoint` | The endpoint that answers a path, whatever its parameters are called: its domain, handler, guards, models with where they are defined, docs that mention it, and the screens of connected repositories that call it | `threadline endpoint [METHOD] <path>` |
| `endpoint_impact` | What a change reaches in the connected repositories: endpoints it removes, moves or changes with the screens and modules that call each (repo, screen, file, line), and calls that reach no endpoint. The working folder, or `ref` (branch, commit, `base..head`), `id` (a feature) or `thread` | `threadline impact [<ref>]` |
| `work_report` | A report of what was done, what is in progress and what is next for a period (`this_week`, `last_week`, `since_last`, or `from` and `to` days), for one repository or `all`, as Markdown: Threadline's features and collected work together, each with a sentence, its pull requests and state | `threadline report last-week` |
| `pr_checks` | Remote CI of a pull request: its checks and, when one failed, the failing step, the failed tests and the end of the job's log; without `pr`, your open pull requests with their state | `threadline ci <pr>` |
| `tidy_suggestions` | Clean-ups of the map and docs index waiting for review | `threadline tidy` |
| `tidy` | Ask the agent for clean-ups (`look: true`), or accept and reject them (needs `confirm: true`) | `threadline tidy run` / `accept` / `reject` |
| `best_of_n` | Run the same task on 2–4 attempts at once, each in its own folder, with different agents or models | `threadline attempts start FEAT-3` |
| `get_attempts` | The attempts side by side: state, files and lines changed, checks, last reply, recommendation | `threadline attempts FEAT-3` |
| `compare_attempts` | A read-only agent compares the finished attempts and recommends one, with reasons | `threadline attempts compare FEAT-3` |
| `pick_attempt` | Keep one attempt (its changes go into the feature) or drop all; other folders are removed (needs `confirm: true`) | `threadline attempts pick FEAT-5` |
| `mail_inbox` | A feature's messages in its lead's mailbox: questions, reports, replies, notes from the person | `threadline orchestration inbox` |
| `mail_send` | Message the lead or a worker (`send`, `report`, `reply`); it reaches its session now or on its next turn | `threadline orchestration send FEAT-4 "…"` |
| `mail_ask` | Ask the lead (or `to`) and wait for its reply | `threadline orchestration ask "…"` |
| `open_gate` | Stop the task for a decision only the person can make, with options | `threadline orchestration gate "…" --options "A\|B"` |
| `hand_off` | Draft a handoff note, or hand the feature to another agent or a fresh session with it | `threadline handoff FEAT-3 --to codex` |
| `browser_open` | Start the feature's headless browser and open a URL, else its preview | `threadline browser open [url]` |
| `browser_navigate` | Go to a URL, back, forward or reload | `threadline browser goto <url>` / `back` / `forward` / `reload` |
| `browser_snapshot` | The page as an accessibility tree with refs (`e3`) to act on | `threadline browser snapshot [--interactive]` |
| `browser_click` / `browser_hover` | Click or hover an element by ref or CSS selector | `threadline browser click e3` |
| `browser_fill` / `browser_type` | Replace a field's text, or type without clearing | `threadline browser fill e1 "ada@example.com"` |
| `browser_select` / `browser_press` | Pick an option; press a key or chord (`Enter`, `Meta+a`) | `threadline browser select e4 Pro` |
| `browser_scroll` | Scroll the page, or an element into view | `threadline browser scroll down 800` |
| `browser_screenshot` | Save a PNG and say where (`inline: true` also returns it) | `threadline browser screenshot /tmp/a.png` |
| `browser_console` / `browser_network` | Console messages and errors; failed or 4xx/5xx requests | `threadline browser console --errors` |
| `browser_wait` | Until text shows or goes, a selector is visible, the URL matches, or the next load | `threadline browser wait --text "Saved"` |
| `browser_tabs` | List, open, switch and close tabs | `threadline browser tabs` / `tab new` / `tab switch 2` |
| `browser_eval` | Run JavaScript on the app under development (localhost or the preview only) | `threadline browser eval "document.title"` |
| `browser_notes` | Notes the person pinned to elements of the running app and hasn't sent: selector, source file, picture; `resolve` marks them done | `threadline browser notes` / `notes resolve 2` |
| `browser_close` | Close the feature's browser | `threadline browser close` |
| `browser_dblclick` / `browser_check` / `browser_focus` / `browser_clear` | Double-click; tick or untick; focus; empty a field | `threadline browser check e6` |
| `browser_drag` / `browser_upload` / `browser_download` | Drag onto another element; put files on an input; save a download | `threadline browser upload e5 ./a.pdf` |
| `browser_get` / `browser_is` / `browser_find` | Read an element; ask its state; find by role, text, label, placeholder or test id | `threadline browser find text "Save"` |
| `browser_highlight` / `browser_mouse` | Point at an element for the person; mouse at coordinates | `threadline browser mouse click 640 120` |
| `browser_emulate` | Device preset or size, touch, user agent, offline, colour scheme, reduced motion | `threadline browser device iphone-16` |
| `browser_auth` | Headers and HTTP sign-in, kept in the keychain | `threadline browser set headers '{…}'` |
| `browser_clipboard` / `browser_dialog` / `browser_storage` | The page's clipboard; answer a dialog; local and session storage | `threadline browser dialog accept` |
| `browser_profile` | List, create, use, clone and delete the repository's browser profiles | `threadline browser profile use admin` |
| `device_list` / `device_attach` | Simulators, emulators and devices on this Mac; attach a booted one | `threadline device list` / `device attach [name]` |
| `device_snapshot` | The screen as an accessibility tree with refs (`e3`) to tap | `threadline device snapshot [--interactive]` |
| `device_tap` / `device_gesture` | Tap a ref, a label or a 0..1 position; swipe or long-press | `threadline device tap e3` / `swipe 0.5 0.8 0.5 0.2` |
| `device_type` / `device_button` | Type at the focused field; press home, lock, back, recents, volume, enter | `threadline device type "12.50"` / `button home` |
| `device_rotate` / `device_open_url` | Turn an Android device; open an address or an app link | `threadline device rotate landscape` / `open myapp://x` |
| `device_install` | Install a build from the feature folder and start it, or start an app by id | `threadline device install <path>` / `launch <app id>` |
| `device_screenshot` / `device_wait` | Save a picture (`inline: true` returns it); wait for text to show or go | `threadline device screenshot /tmp/a.png` / `wait --text "Saved"` |
| `terminal_list` | The feature's terminal panes: id, tab, kind, title, state, focus | `threadline terminal list FEAT-3` |
| `terminal_create` / `terminal_split` | A new shell (or agent) tab; split a pane right or down | `threadline terminal create FEAT-3` / `terminal split [pane] down` |
| `terminal_send` | Type text and Enter into a pane; answers with `end` | `threadline terminal send <pane> "npm test"` |
| `terminal_wait` | Until text shows, the program ends or the pane goes quiet | `threadline terminal wait <pane> --after <end> --text passed` |
| `terminal_read` | What a pane shows, as plain text | `threadline terminal read <pane> --lines 50` |
| `terminal_close` | Close a pane and stop what runs in it (needs `confirm: true`) | `threadline terminal close <pane>` |
| `list_agent_tools` | Every agent's MCP servers (and which agents have each) and installed skills on this Mac; read-only, no secret values | `threadline tools [servers\|skills]` |
| `ship` | Open a pull request or merge (needs `confirm: true`) | `threadline ship FEAT-3` |
| `merge_pr` | Merge the open pull request (needs `confirm: true`) | — |
| `get_context` | One briefing for an area, path, issue key or words: rules that apply, linked docs, recent changes, decisions, open work, failing checks | `threadline context <query>` |
| `list_rules` | The agent rule files by layer, with their key rules and where they apply | `threadline rules` |
| `ask_docs` | An answer to a question from the docs, reference, wiki, rules, decisions and code, with `[n]` sources (file and line); `passages_only` returns the ranked passages without an agent | `threadline docs ask "<question>" [--passages]` |
| `docs_check` | Stale paragraphs pinned to code, broken links and anchors, references to code that is gone, style; `feature` limits it to one change | `threadline docs check [FEAT-n]` |
| `linear_issues` | Issues of the repository's Linear teams: key, status, priority, assignee, title, link, branch. `mine`, `state`, `assignee`, `query`, `closed`. Read-only | `threadline linear list [words] [--mine]` |
| `linear_issue` | One issue as Markdown: fields, description, sub-issues, relations, links, comments. No `key` = the issue of your feature or branch. Read-only | `threadline linear show [KEY]` |
| `linear_update` | Without `confirm: true`, what would change (`status: Todo → In Review`). With it, changes the issue for the whole team: `state`, `priority`, `assignee`, `labels`, `title`, `description`, by name | `threadline linear update [KEY] --state … [--confirm]` |
| `linear_comment` | Without `confirm: true`, the comment as it would be posted. With it, posts it as the person | `threadline linear comment [KEY] <text> [--confirm]` |
| `linear_create` | Without `confirm: true`, what would be created. With it, creates the issue | `threadline linear create <title> [--confirm]` |
| `confluence_status` | Whether Confluence is connected, the spaces and pages read as docs with each page's version, editor and labels, what needs the person | `threadline confluence status` |
| `confluence_search` | Spaces this account sees and pages matching `query` (words or CQL). Read-only | `threadline confluence search <words>` |
| `confluence_read` | A Confluence page as Markdown, by doc path, page id, link or title. Read-only | `threadline confluence read <target>` |
| `confluence_publish` | A repository doc as a new page under `parent` or as the next version of `page`. Without `confirm: true`, the plan only; never writes over a page that is newer in Confluence | `threadline confluence publish <doc> --parent <page>` / `--to <page>` `--confirm` |
| `confluence_comment` | Without `text`, the comments on a page with replies and resolution. With `text` (and `reply_to`) or `resolve`, writes only with `confirm: true` | |
| `notion_status` | Whether Notion is connected, the pages read as docs with each copy's state, where each kind of doc is published | `threadline notion status` |
| `notion_search` | Pages and databases shared with the Notion integration that match `query`. Read-only | `threadline notion search <words>` |
| `notion_read` | A Notion page as Markdown, by doc path, page id or link. Read-only | `threadline notion read <target>` |
| `notion_publish` | Without `confirm: true`, the plan only (create, update, unchanged, skip per doc). With it, publishes that plan. Only kinds the person switched on go out | `threadline notion publish [paths…] --dry-run` / `--confirm` |
| `release_notes` | Release notes drafted from shipped features, collected work and commits since the last tag (or `since`), in the changelog's style; `write` puts them under Unreleased | `threadline release-notes [--since <tag>] [--write]` |
| `guide` | This manual | `threadline guide` |

Every tool answers with a short summary for you to read and the same facts as compact JSON (`structuredContent`).
Long waits are capped: `wait_for` and `run_checks` return after their timeout with the work still going; call
them again.

Prompts: `build_feature` (a description) and `check_and_ship` (a feature) walk through the workflow above.

## Get context before you change something

Threadline reads the repository's rule files (`AGENTS.md`, `CLAUDE.md`, skills, subagents, commands, and the docs they point to), its docs index, its commits and its features. Ask for what bears on the place you are about to work in:

    threadline context billing                 # an area: a map area, or a folder of code such as app/billing
    threadline context app/orders/service.py   # a path
    threadline context ABC-123                 # an issue key: its commits and collected thread, and where they landed
    threadline context "export orders"         # words
    threadline context                         # the whole repository
    threadline context billing --budget 600 --json

The answer is one briefing, in this order: **Rules** that apply, most specific first (a rule file scoped to the place, then ones that name its files or its area, then the ones that apply everywhere), each with its path and key lines; **Docs** with a one-line summary and path, marked when they may be out of date; **Recent changes** (commits that touched it); **Decisions** (decision records about the place, accepted ones first, each with its path); **Work threads** (sessions, commits and pull requests collected outside Threadline, when the repository collects them); **Open work** (features not shipped yet); **Failing checks**. Every path in it is a file you can read for the full text.

`--budget <tokens>` (default 1200, at least 200) cuts the briefing: the lines of general rules, older commits and extra docs go first; a rule scoped to the place and a failing check go last. The same question gives the same text until the repository changes, so it is safe to cache. Over MCP it is `get_context {query, budget}`; `structuredContent` holds the same facts.

Folders outside the repository (a notes vault a global `CLAUDE.md` points to) are part of a briefing only after the person allowed them on the Rules screen. Anything that looks like secrets is never read.

## Work with the Linear issue

When the person's team tracks work in Linear and it is connected (Threadline → Issues), read the issue before you start and say what you did when you finish:

    threadline linear show                      # the issue of this feature or branch, with its comments
    threadline linear list --mine               # what is assigned to the person

Changing an issue or commenting on it is visible to the person's whole team. Each write first tells you what it would do; show that to the person, and only then run it again with `--confirm` (MCP: `confirm: true`):

    threadline linear comment "Opened #42: the export now streams. Ready for review."
    threadline linear update --state "In Review"

Never confirm a write the person didn't ask for or agree to. Give statuses, people and labels by name; if a name doesn't exist, the error lists the ones that do.

## Rule checks

A repository can enforce some of its rules as checks (Rules → **Enforce**). They run in the git hooks (when the person installed them), in Threadline's ship, and in CI:

    threadline check-rules --from origin/main   # the branch's commits and changes; exit 1 names each broken rule and its file
    threadline check-rules --hook pre-commit    # what the hooks call

A block looks like `Blocked by rule "Don't add comments" (AGENTS.md): 50% of 12 added lines are comments (at most 20%)`. Change what you are committing so it follows the rule; agents can't override a check (`THREADLINE_OVERRIDE` is ignored when an agent CLI's variables are set).

### The pointer at session start

A person can turn on **Rules → Context for agents → Hand it over when a session starts** for a repository. A Claude Code or Codex session started there then begins with three lines: how many rule files, docs and areas Threadline holds for the repository, and the two ways to ask (`threadline context …`, `get_context`). It is a pointer, never the rules themselves; call for the briefing when you know where you will work. It is off by default, the hook sits next to the person's other hooks, and turning it off removes only it.

## Test the app in a browser

Each feature has its own headless browser. The person sees it live in the feature's **Browser** pane, with a log of
what you did, and can take over at any time; while they drive, actions answer `rejected` ("The person took over")
and reading still works. Ask them, or wait, then carry on.

    threadline browser open                       # the feature's preview (started if it's set up), or pass a URL
    threadline browser snapshot --interactive     # - textbox "Email" [ref=e1]  - button "Sign in" [ref=e2]
    threadline browser fill e1 "ada@example.com"
    threadline browser click e2                   # answers with the page and any new console errors
    threadline browser wait --text "Welcome"
    threadline browser console --errors           # and: network, screenshot <path>, tabs, eval "<js>"

Take a snapshot before acting and again after the page changes; refs stay the same while an element is on the page.
A ref or a CSS selector works wherever an element is asked for. `eval` runs only on localhost or the preview's
address. Over MCP the same commands are the `browser_*` tools with `id` for the feature.

Beyond clicking and typing:

    threadline browser find role button --name Save   # or: find text|label|placeholder|testid <value>; gives refs
    threadline browser get text e3                    # text, html, value, attr <name>, box; get url / get title
    threadline browser is checked e7                  # visible, enabled, checked, focused, editable
    threadline browser check e6                       # and: uncheck, dblclick, focus, clear, highlight, scrollintoview
    threadline browser drag e4 e9                     # HTML drag and drop and pointer drags
    threadline browser upload e5 ./receipt.pdf        # a file input, or the picker a button opens
    threadline browser download e8 --to ./out         # clicks and waits for the file
    threadline browser mouse click 640 120            # move, down, up, click, wheel <dy>
    threadline browser dialog accept [text]           # answer an alert, confirm or prompt; commands tell you one is open
    threadline browser clipboard write "ABC-123"      # the page's own clipboard; the Mac's is never touched
    threadline browser storage local get cart         # local|session get|set|remove|clear|list (localhost or the preview)

Emulate and set up:

    threadline browser device iphone-16               # iphone-se, pixel-9, galaxy-s24, ipad-air, ipad-pro, laptop, desktop,
                                                      # or --width --height --dpr --touch --ua
    threadline browser media dark reduce              # colour scheme and reduced motion; `reset` goes back
    threadline browser offline on
    threadline browser set headers '{"X-Team":"blue"}'   # sent with every request; --clear removes them
    echo "$PASSWORD" | threadline browser set credentials ada --password-stdin   # HTTP sign-in

Headers and sign-ins belong to the browser profile, sit in the keychain and never appear in replies or the
activity log. Profiles are the repository's: `profile list`, `profile create admin`, `profile use admin` (reopens
the page signed in as that profile), `profile clone admin-2 [--from admin]` and `profile delete admin-2`. `default`
is the feature's own. A profile runs in one feature's browser at a time; a second one is refused with the feature
that has it. The person can let new browsers start with the preview's cookies (a switch in the pane; you can't).

## Test the app on a simulator or emulator

Each feature can attach one booted iOS simulator, Android emulator or Android device. The person sees it live in the
feature's **Device** pane with a log of what you did, and can take over; while they drive, actions answer `rejected`
and looking still works. You can't boot a device: when none is running, ask the person to boot one in the pane.

    threadline device list                        # what is there, and which are booted
    threadline device attach                      # the only booted one, or: attach "iPhone 17 Pro"
    threadline device snapshot --interactive      # - TextField "Amount" [ref=e3]  - Button "Add expense" [ref=e4]
    threadline device tap e3                      # or an exact label: tap "Add expense"; or a position: tap 0.5 0.73
    threadline device type "12.50"
    threadline device button enter                # home, lock, enter, backspace; Android also back, recents, volume_up
    threadline device wait --text "Saved 12.50"
    threadline device screenshot /tmp/budget.png  # and: record /tmp/flow.mp4 --seconds 8

- Take a snapshot before acting and again after the screen changes: refs point into the last snapshot. Positions are
  0..1 from the top left of the screen as it is turned now, so the same numbers work on every device size.
- `swipe x1 y1 x2 y2 [--duration ms]` scrolls and drags; `press` (or `tap --hold ms`) is a long press.
- `open <url>` opens a web address or an app link; `install <path>` puts a built `.app` or `.apk` from the feature
  folder on the device and starts it when its id can be read; `launch <app id>` starts an installed app.
- `rotate` works on Android only, and nothing can pinch: `simctl`, `idb` and `adb` send one finger at a time. The
  answer says so; use the app's own controls or ask the person.
- Over MCP the same commands are the `device_*` tools with `id` for the feature.

## Run commands in the feature's terminals

A feature's terminals are real shells in its folder that the person sees in the feature's **Terminal**. Open your own
pane rather than typing into one the person uses, and close it when you are done.

    threadline terminal create --title "tests"     # prints the pane id; --agent claude|codex starts an agent instead
    threadline terminal send <pane> "npm test"     # prints where the output stood: --after 412
    threadline terminal wait <pane> --after 412 --text "passed" --timeout 120
    threadline terminal read <pane> --lines 50     # plain text, secrets masked
    threadline terminal split <pane> down          # a second shell under it
    threadline terminal close <pane>

- An agent terminal that Threadline put to sleep after sitting idle wakes for `send`: it starts again on its saved session
  first, then gets the text, and `send` says **Woke the terminal and sent.** `read` and `wait` on a sleeping pane fail until then.
- `wait` returns when the text shows (exit 0), the program ends (`--exit`), or nothing was printed for `--idle`
  seconds (2 by default when nothing else is asked). It exits 124 on a timeout and 1 when the program ended first.
  Always pass `--after` with the `end` that `send` printed, so output from before your command doesn't match.
- One `send` types at most 16 KB; put long input in a file. `send "\u0003"` over MCP, or `--no-enter`, sends keys
  without Enter. A feature holds at most 24 panes.
- Over MCP the same commands are the `terminal_*` tools. `terminal_close` needs `confirm: true`: close panes you
  opened, and ask before closing one the person opened.

## See which tools each agent has

    threadline tools servers      # every MCP server in Claude Code, Codex, Cursor and the others' settings, and which agents have it
    threadline tools skills       # skills installed for Claude Code and Codex, yours and this repository's

This is read-only. Adding a server to several agents, installing a skill and exporting skills happen in the app, under
Settings → **Tools for agents**, where the person sees the change to each settings file before it is written. Ask them
there rather than editing another agent's settings yourself.

## Examples

Start and build a feature, from the command line:

    threadline feature new "Show the cart count in the header" --json
    threadline spec approve FEAT-7
    threadline run FEAT-7 "Build it. Keep the header component's tests passing."
    threadline wait FEAT-7 --timeout 540
    threadline diff FEAT-7
    threadline checks run FEAT-7
    threadline ship FEAT-7 --pr

The same over MCP: `create_feature {description}` → `get_feature {id}` → `answer_spec_question` / `approve_spec` →
`send_message {id, message}` → `wait_for {ids: ["FEAT-7"], timeout_seconds: 300}` → `get_diff` → `run_checks` →
ask the person → `ship {id, confirm: true}`.

## Try several ways (best of N)

When a task has more than one reasonable approach, or you want to compare agents or models, run it as attempts
instead of one build. Each attempt is a worker feature with its own folder and branch, started from the feature's
branch, so they never touch each other:

    threadline attempts start FEAT-3 --agents claude,codex,codex:o3 --prompt "Add the coupon field"
    threadline wait FEAT-4 FEAT-5 FEAT-6 --timeout 540
    threadline attempts FEAT-3                 # side by side: state, files, +/-, checks, last reply
    threadline attempts diff FEAT-5            # one attempt's patch
    threadline attempts compare FEAT-3 --wait  # a read-only agent recommends one, with reasons
    threadline attempts pick FEAT-5 --keep FEAT-6

- `--agents` takes 2 to 4 entries; `agent:model` picks a model. Without `--prompt` every attempt builds the spec.
  The feature's spec must be approved, and an agent at its plan limit is refused; pick another.
- The repository's checks run by themselves in each attempt's folder when it finishes.
- `pick` brings the winner's changes into the feature's own folder and branch (the feature is built after that) and
  removes the other attempts' folders; `--keep` keeps some. Their branches and threads stay. `attempts drop FEAT-3`
  keeps none. Over MCP, `pick_attempt` needs `confirm: true`: ask the person first.
- One group of attempts is open at a time per feature; start the next round after picking or dropping.

## Hand off to another agent

When an agent hits its plan limit, gets stuck, or another agent suits the rest of the work better, hand the feature
off. The next agent (or a fresh session of the same one) starts in the same folder from a written note: the goal, a
link to the spec, what's done (commits, files, the last reply), what's left (done-when items not reported done,
messages not sent yet), open questions and the last errors (failed checks, why the last run stopped, refused
commands).

    threadline handoff FEAT-3 --to codex --draft > note.md     # read and edit it
    threadline handoff FEAT-3 --to codex --note-file note.md
    threadline handoff FEAT-3                                   # a fresh session of the same agent, drafted note

A running agent is stopped first; `--keep-running` lets it finish its turn and then hands off. Over MCP, `hand_off`
without `note` returns the draft and changes nothing; call it again with the note (edited or as drafted).

## Errors

With `--json`, a failed command prints `{"ok": false, "error": {"code", "message", "fix"}}`; MCP tools answer with
`isError: true` and the same object under `structuredContent.error`. `fix` says what to do next.

| Code | Means | Do |
|---|---|---|
| `usage` | Wrong command, option or argument (exit code 2) | Read `fix`, or `threadline help <command> --json` |
| `not_a_repo` | No repository given and not run inside one | Pass `repo` / `--repo <path>`; `list_repos` |
| `no_feature` | No feature named, or it doesn't exist | `all_work` / `threadline status` for ids |
| `service_unreachable` | The background service doesn't answer | Open Threadline, or `threadline daemon status` |
| `rejected` | The app refused; the message says why (e.g. the spec is already approved) | Follow the message |
| `blocked` | Not possible yet (nothing to ship, no checks command) | Do what `fix` says first |
| `needs_confirm` | `ship` or `merge_pr` without `confirm: true` | Ask the person, then call again with `confirm: true` |
| `failed` | Anything else | Read the message; retry once |

Exit codes: 0 ok, 1 failed (also failing checks or journeys), 2 usage, 3 `ask` or `gate` got no answer yet, 124 `wait` timed
out while the work goes on.

## Inside a Threadline run

When Threadline itself starts you, `threadline` is on your PATH, `$THREADLINE_FEATURE` is the feature you work on
and `$THREADLINE_REPO` its repository. Commands that take a feature use yours when you leave it out.

### Split work across workers (you are the lead)

Start a worker for a part of your feature that can be done on its own. Each worker is a feature with its own folder
and branch, started from your branch, and its agent starts right away:

    threadline feature new "API" --parent $THREADLINE_FEATURE --agent codex --prompt "Add POST /gift-cards/redeem with tests. Only touch src/api."

- `--agent` is `claude` or `codex`. Give each worker a self-contained prompt: the goal, the files it may touch, and how to check it.
- A worker that needs another one's result first: add `--after FEAT-4` (or `--after FEAT-4,FEAT-5`). It starts by itself once
  those are done, and gives up if one fails. Only a few agents work at once in a repository (3 unless the person changed it); later workers wait for a free slot.
- A worker that should start from another worker's changes (a tester after an implementer): add `--input-from FEAT-4` (a worker of the
  same lead). It waits for FEAT-4 and starts in its own folder at FEAT-4's saved result; later changes to FEAT-4 leave that result as it was.
- Workers can start their own workers the same way, up to 3 levels below the first lead.
- Wait for workers. `wait` returns when every one has settled (done, failed or stopped) or as soon as one asks a question:

      threadline wait FEAT-4 FEAT-5 --timeout 540

  Run it with your shell tool's longest timeout. If it times out, run it again; the workers keep going.
- Answer a worker that asked something: `threadline reply FEAT-4 "Use the coupon field"`.
  If the answer is not yours to give, ask the person instead and wait.
- Read a worker's result: `threadline feature show FEAT-4` (its last reply is under "Said").
- Bring its changes into your folder, then check them: `threadline diff FEAT-4 | git apply`
- Write progress to the log the person sees: `threadline note "API done, starting UI"`.
- Message a worker while it works: `threadline orchestration send FEAT-4 "Rebase on FEAT-5's result first"`. It goes
  straight into its session when its agent takes input mid-turn, else as its next turn; an idle worker wakes up with it.
  Claude Code and Codex workers read each other's messages the same way.
- Read what workers sent you: `threadline orchestration inbox`. Answer a question a worker asked you with
  `threadline orchestration reply FEAT-4 "Use the refunds table"`; a worker waiting on it gets the answer at once.
- Send a worker more work: `threadline run FEAT-4 "Also handle expired cards"`. Stop one: `threadline stop FEAT-4`.

### Message your lead (you are a worker)

    threadline orchestration ask "Which table holds refunds?"      # waits for the lead's reply (--to FEAT-n, --timeout)
    threadline orchestration report "API done, starting tests"     # progress; wakes the lead
    threadline orchestration inbox                                 # what the lead, other workers or the person sent you

A reply that comes after `ask` gave up arrives as your next message. `ask` exits 3 when no reply came.

### Stop for the person's decision

Some calls are not an agent's to make: dropping data, changing scope, spending money, picking between two designs.
Open a gate; your feature waits on the person until they pick, with a card in the app and a notification:

    threadline orchestration gate "Drop the legacy_orders column?" --options "Drop it|Keep it"

It waits up to 10 minutes and prints the decision. If none came, it exits 3: finish your turn saying you wait for the
decision; it arrives as your next message. Only the person resolves a gate.

### Ask (you are a worker, or you need the person)

    threadline ask "Should the card number field reuse the coupon field?"

It waits for the answer (from your lead, or from the person in the app) and prints it. Default wait is 10 minutes
(`--timeout SECS`). If no answer comes in time, finish your turn and say what you are waiting for; the answer
arrives as your next message. When you are done, end with a short summary of what you changed and how you checked it.

## All commands

    threadline status                  every feature, its workers and what each is doing
    threadline feature show FEAT-4     one feature: state, spec, last reply, folder, files changed
    threadline folder FEAT-4           its folder (a git worktree), branch and base commit
    threadline diff FEAT-4             its changes as a patch, new files included
    threadline run FEAT-4 "message"    send a message; starts or continues the feature's agent
    threadline spec approve FEAT-4     approve a feature's spec
    threadline checks run FEAT-4       run the repository's checks in its folder and wait for the result
    threadline wait FEAT-4 --checks    wait for checks someone else started
    threadline ship FEAT-4 --pr        open a pull request (--merge merges into the base branch)
    threadline map run <screen> --wait run a feature-map screen's journeys and wait (or: threadline wait --map <screen>)
    threadline map run --all --wait    run every screen, one after another (--failing, --out-of-date)
    threadline feature from <address>  start from a pull request or issue address or key (says which feature is already tied to it)
    threadline reference find ABC-123  features and collected threads tied to an address, an issue key or #12 (reference list|add|remove for a feature's links)
    threadline search "free shipping"  full text of every agent session of the repository: what was asked, said and called (--all, --role user|agent|tool, --since 7d)
    threadline threads find ENG-12     work collected outside Threadline for an issue key, #pr, a pull request address or text (threadline threads lists all)
    threadline threads show ENG-12     one collected thread: sessions with what was asked, commits, pull requests, changed folders
    threadline domains                 a backend's domains with endpoint, table and doc counts (domains show <id>, domains find <text>)
    threadline endpoint POST /orders   the endpoint behind a path: handler file and line, guards, models, and the screens of connected repositories that call it
    threadline impact                  what your change reaches in connected repositories: removed, moved and changed endpoints with the screens that call them (impact <branch|commit|base..head>, --feature FEAT-3; exit 1 when something is reached)
    threadline report last-week        done, in progress and next from features and collected work, as Markdown (--plain, --all, --from 2026-03-02 --to 2026-03-08; --mark remembers where it ended for since-last)
    threadline ci 214                  remote CI of a pull request: what failed, the failing step and the end of its log (exit 1 when it failed; without a number: the pull request of the branch you are on)
    threadline tidy run --wait         ask the agent for clean-ups of the map and docs index, then list them (threadline tidy)
    threadline tidy accept <id>…       apply proposals and commit them (--all for every one); threadline tidy reject <id>… turns them down
    threadline attempts start FEAT-4   run the same task on 2–4 attempts (--agents claude,codex[:model], --prompt)
    threadline attempts FEAT-4         the attempts side by side; attempts diff/compare/pick/drop act on them
    threadline orchestration inbox     messages to and from this feature; ask, report, reply FEAT-n, send FEAT-n, gate "…" --options "A|B"
    threadline handoff FEAT-4 --to codex  hand off with a written note (--draft prints it, --note-file sends yours)
    threadline browser open [url]      the feature's headless browser: open, goto, back, reload, snapshot, click, fill,
                                       type, select, press, scroll, screenshot, console, network, wait, tabs, tab, eval, close
    threadline device attach [name]    the feature's simulator, emulator or device: list, attach, detach, snapshot, tap, press,
                                       swipe, type, button, rotate, open, install, launch, screenshot, record, wait
    threadline terminal create FEAT-4  a new shell in the feature's folder (--agent claude|codex, --title); prints its pane
    threadline terminal list FEAT-4    terminals open in the feature's folder
    threadline ports FEAT-4            servers the feature runs and their ports (no id: the repository; --all: every repository)
    threadline terminal split [pane] [right|down]   split a pane (the focused one by default)
    threadline terminal read <pane>    what a terminal shows (--lines n, --after <end>)
    threadline terminal send <pane> "npm test"       types it and Enter; prints the output's end for wait --after
    threadline terminal wait <pane> --after <end> --text passed   or --exit, or --idle <s>; exit 124 on --timeout
    threadline terminal rename <pane> "dev server"   and: threadline terminal close <pane>
    threadline tools [servers|skills]  MCP servers and skills of every agent on this Mac (read-only)
    threadline context <query>         one briefing: rules, docs, recent changes, open work, failing checks (--budget, --json)
    threadline rules                   the agent rule files by layer
    threadline mcp                     the MCP server
    threadline help <command> --json   one command's options and result, machine-readable
