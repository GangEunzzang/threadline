use serde_json::{json, Value};

pub struct Opt {
    pub name: &'static str,
    /// What the value looks like; `None` for a plain flag.
    pub value: Option<&'static str>,
    pub about: &'static str,
}

pub struct Cmd {
    pub name: &'static str,
    pub group: &'static str,
    pub usage: &'static str,
    pub about: &'static str,
    pub options: &'static [Opt],
    /// What `result` holds with `--json`.
    pub result: &'static str,
    pub example: &'static str,
}

const fn opt(name: &'static str, value: Option<&'static str>, about: &'static str) -> Opt {
    Opt { name, value, about }
}

const REPO: Opt = opt("repo", Some("<path>"), "Repository (default: the one you're in)");
const FEATURE: Opt = opt("feature", Some("FEAT-n"), "Whose browser (default: the feature you run in)");

const DEVICE_FEATURE: Opt = opt("feature", Some("FEAT-n"), "Whose device (default: the feature you run in)");
const TERM_FEATURE: Opt = opt("feature", Some("FEAT-n"), "Whose terminals (default: the feature you run in)");

pub const VERSION: u32 = 1;

pub const COMMANDS: &[Cmd] = &[
    Cmd { name: "status", group: "Features", usage: "threadline status", about: "Every feature with its workers and state", options: &[REPO], result: "[{id, title, state, step, agent, parent, workers, updated_ms}]", example: "threadline status --json" },
    Cmd { name: "features list", group: "Features", usage: "threadline features list", about: "The same, as a flat list", options: &[REPO], result: "[{id, title, state, step, agent, parent, workers, updated_ms}]", example: "threadline features list --json" },
    Cmd {
        name: "feature new",
        group: "Features",
        usage: "threadline feature new \"<description>\"",
        about: "Start a feature; with --parent, a worker for part of FEAT-n's work",
        options: &[
            opt("from", Some("<branch>"), "Branch to start from"),
            opt("prompt", Some("<text>"), "Approve the spec and send this to the agent"),
            opt("approve", None, "Approve the drafted spec right away"),
            opt("parent", Some("FEAT-n"), "Start a worker of FEAT-n (3 levels deep at most)"),
            opt("agent", Some("claude|codex"), "Agent for the first message"),
            opt("after", Some("FEAT-a,FEAT-b"), "Start the worker once these are done"),
            opt("input-from", Some("FEAT-a"), "Start the worker from this worker's saved result"),
            opt("only", Some("<folder,folder>"), "Check out only these folders in the feature's folder (git sparse-checkout)"),
            REPO,
        ],
        result: "The feature: {id, title, spec, spec_approved, questions, last_run, …}",
        example: "threadline feature new \"Show the cart count in the header\" --json",
    },
    Cmd { name: "feature from", group: "Features", usage: "threadline feature from <pull request or issue address | ABC-123 | #12>", about: "Start a feature from a pull request (on top of its branch, with its text, review comments and failing checks as the spec) or an issue; says which feature is already tied to it instead", options: &[opt("new", None, "Start another even when a feature is already tied to it"), REPO], result: "The feature, or {link, features, threads, can_start} when one is already there", example: "threadline feature from https://github.com/acme/shop/pull/12" },
    Cmd { name: "reference list", group: "Features", usage: "threadline reference list [FEAT-n]", about: "Addresses attached to the feature: pull requests, issues, any page", options: &[REPO], result: "[{url, title, kind, key, at_ms}]", example: "threadline reference list FEAT-3 --json" },
    Cmd { name: "reference add", group: "Features", usage: "threadline reference add [FEAT-n] <url>", about: "Attach an address to the feature", options: &[opt("title", Some("<text>"), "What to call it"), REPO], result: "The feature's references", example: "threadline reference add FEAT-3 https://github.com/acme/shop/issues/9" },
    Cmd { name: "reference remove", group: "Features", usage: "threadline reference remove [FEAT-n] <url>", about: "Detach an address from the feature", options: &[REPO], result: "The feature's references", example: "threadline reference remove FEAT-3 https://github.com/acme/shop/issues/9" },
    Cmd { name: "reference find", group: "Features", usage: "threadline reference find <address | ABC-123 | #12>", about: "Features and collected threads tied to a pull request or issue address, an issue key or a number", options: &[REPO], result: "{link, features: [{id, title}], threads: [{id, title}], can_start}", example: "threadline reference find ABC-123 --json" },
    Cmd { name: "feature show", group: "Features", usage: "threadline feature show [FEAT-n]", about: "State, spec, last reply, folder and files", options: &[REPO], result: "The feature with {state, said}", example: "threadline feature show FEAT-3 --json" },
    Cmd { name: "spec approve", group: "Features", usage: "threadline spec approve [FEAT-n]", about: "Approve the spec so building can start", options: &[REPO], result: "The feature", example: "threadline spec approve FEAT-3" },
    Cmd { name: "run", group: "Features", usage: "threadline run [FEAT-n] \"<message>\"", about: "Send a message; starts or continues the agent", options: &[opt("agent", Some("claude|codex"), "Which agent"), REPO], result: "The feature; `queued` is non-empty when it waits for the current turn", example: "threadline run FEAT-3 \"Build it\"" },
    Cmd { name: "stop", group: "Features", usage: "threadline stop [FEAT-n]", about: "Stop the agent", options: &[opt("all", None, "Also stop its workers"), REPO], result: "null, or the number of agents stopped with --all", example: "threadline stop FEAT-3" },
    Cmd { name: "checks run", group: "Features", usage: "threadline checks run [FEAT-n]", about: "Run checks and wait for the result (exit 1 when they fail)", options: &[opt("command", Some("<cmd>"), "Command to run instead of the repository's"), opt("no-wait", None, "Start them and return"), REPO], result: "{command, running, ok, output, duration_ms}", example: "threadline checks run FEAT-3 --json" },
    Cmd { name: "ship", group: "Features", usage: "threadline ship [FEAT-n]", about: "Open a pull request (or merge with --merge)", options: &[opt("merge", None, "Merge into the base branch instead"), opt("draft", None, "Open the pull request as a draft"), opt("pr", None, "Open a pull request (the default)"), REPO], result: "{method, target, url, commit}", example: "threadline ship FEAT-3 --pr" },
    Cmd { name: "map run", group: "Features", usage: "threadline map run <screen> | --all", about: "Run a feature-map screen's journeys, or every screen one after another", options: &[opt("all", None, "Every screen"), opt("failing", None, "With --all: only failing screens"), opt("out-of-date", None, "With --all: only out-of-date screens"), opt("wait", None, "Wait and print how each went (exit 1 on a failure)"), opt("timeout", Some("<s>"), "Stop waiting after this many seconds (exit 124)"), REPO], result: "{screen} or the batch {items: [{screen, outcome}]}", example: "threadline map run --all --wait --json" },
    Cmd { name: "context", group: "Agents", usage: "threadline context [<area | path | issue key | words>]", about: "One briefing for an agent: the rules that apply (most specific first), linked docs, recent changes, open work and failing checks. No query covers the whole repository", options: &[opt("budget", Some("<tokens>"), "Cut the briefing to about this many tokens (default 1200); the least specific parts go first"), REPO], result: "{query, target: {kind, label, paths, area}, rules: [{path, title, layer, kind, fit, lines}], docs: [{path, title, summary, stale}], changes: [{sha, subject, files}], threads, open, failing, budget, tokens, trimmed}", example: "threadline context billing --budget 800" },
    Cmd { name: "linear status", group: "Agents", usage: "threadline linear [status]", about: "Whether Linear is connected, the teams this repository shows, how many issues are open and yours, and whether Threadline's own status moves are on", options: &[REPO], result: "{link, workspace: {name, url_key, me}, picked, auto, problem, synced_ms}", example: "threadline linear status --json" },
    Cmd { name: "linear list", group: "Agents", usage: "threadline linear list [<words>] [--mine] [--state <name>] [--assignee <me|none|name>] [--closed]", about: "Issues of the repository's Linear teams, from what Threadline keeps on this Mac. Open ones unless --closed. Read-only", options: &[opt("mine", None, "Only issues assigned to you"), opt("state", Some("<name>"), "Only this status"), opt("assignee", Some("<me|none|name>"), "Only this person's"), opt("closed", None, "Also completed and canceled issues"), REPO], result: "{issues: [{key, title, status, priority, assignee, url, branch}]}", example: "threadline linear list --mine" },
    Cmd { name: "linear show", group: "Agents", usage: "threadline linear show [<KEY>]", about: "One issue as Markdown: fields, description, sub-issues, relations, links and comments. Without a key, the issue of the feature you are in or the one your branch names. Read-only", options: &[REPO], result: "{issue, description, comments, relations, attachments, events}", example: "threadline linear show ABC-123" },
    Cmd { name: "linear create", group: "Agents", usage: "threadline linear create <title> [--team <KEY>] [--state <name>] [--priority <word>] [--assignee <me|name>] [--labels a,b] [--description <text>] [--parent <KEY>] [--confirm]", about: "Creates an issue in Linear. Without --confirm it only says what would be created", options: &[opt("team", Some("<KEY>"), "The team, when the repository shows several"), opt("state", Some("<name>"), "Status by name"), opt("priority", Some("<none|urgent|high|medium|low>"), "Priority"), opt("assignee", Some("<me|name|email>"), "Who it is for"), opt("labels", Some("<a,b>"), "Labels by name, comma-separated"), opt("description", Some("<text>"), "Markdown"), opt("parent", Some("<KEY>"), "Make it a sub-issue"), opt("confirm", None, "Write to Linear"), REPO], result: "{created, draft} or {created: true, issue}", example: "threadline linear create \"Retry failed exports\" --priority high --confirm" },
    Cmd { name: "linear update", group: "Agents", usage: "threadline linear update [<KEY>] [--state <name>] [--priority <word>] [--assignee <me|none|name>] [--labels a,b] [--title <text>] [--description <text>] [--confirm]", about: "Changes an issue in Linear. Without --confirm it only lists what would change, like `status: Todo → In Review`", options: &[opt("state", Some("<name>"), "Status by name"), opt("priority", Some("<none|urgent|high|medium|low>"), "Priority"), opt("assignee", Some("<me|none|name|email>"), "Who it is for"), opt("labels", Some("<a,b>"), "Replaces the labels"), opt("title", Some("<text>"), "New title"), opt("description", Some("<text>"), "Replaces the description"), opt("confirm", None, "Write to Linear"), REPO], result: "{updated, changes: [string], issue?}", example: "threadline linear update ABC-123 --state \"In Review\" --confirm" },
    Cmd { name: "linear comment", group: "Agents", usage: "threadline linear comment [<KEY>] <text> | --text <text> [--confirm]", about: "Posts a comment on an issue as you. Without --confirm it only shows the comment", options: &[opt("text", Some("<text>"), "The comment, Markdown"), opt("confirm", None, "Post it"), REPO], result: "{posted, body} or {posted: true, comment}", example: "threadline linear comment ABC-123 \"Fixed in #42; ready for QA.\" --confirm" },
    Cmd { name: "confluence status", group: "Agents", usage: "threadline confluence status", about: "Whether Confluence is connected, the spaces and pages this repository reads as docs with each page's version, and what needs you (a revoked token, a page that is gone)", options: &[REPO], result: "{connection: {state, site, user, spaces}, sources, docs: [{path, page, title, url, version, editor, labels}], synced_ms, issue}", example: "threadline confluence status" },
    Cmd { name: "confluence search", group: "Agents", usage: "threadline confluence search [<words | CQL>]", about: "Spaces this account sees and pages matching the words, or a CQL query such as space = ENG and label = runbook. Read-only", options: &[], result: "{spaces: [{id, key, name, url}], pages: [{id, title, space, url}]}", example: "threadline confluence search runbook" },
    Cmd { name: "confluence read", group: "Agents", usage: "threadline confluence read <doc path | page id | Confluence link>", about: "A Confluence page as Markdown: the copy kept here when the page is read as a doc, else straight from Confluence. Read-only", options: &[REPO], result: "{title, url, version, path, markdown}", example: "threadline confluence read threadline/confluence/rollback-1005.md" },
    Cmd { name: "confluence publish", group: "Agents", usage: "threadline confluence publish <doc path> (--parent <page> | --to <page>) [--title <title>] [--dry-run | --confirm]", about: "Publishes a repository doc to Confluence: a new page under --parent, or the next version of the page named by --to (a page read here, by doc path, id, link or title). Nothing is written without --confirm; a page that moved on in Confluence since it was read is not written over", options: &[opt("parent", Some("<page>"), "Create the page under this one"), opt("to", Some("<page>"), "Save as the next version of this page"), opt("title", Some("<title>"), "The page's title; the doc's first heading otherwise"), opt("dry-run", None, "Print the plan and stop"), opt("confirm", None, "Write to Confluence"), REPO], result: "{action, title, place, blocks, done, url, version}", example: "threadline confluence publish docs/checkout.md --parent Runbooks --confirm" },
    Cmd { name: "notion status", group: "Agents", usage: "threadline notion status", about: "Whether Notion is connected, which pages this repository reads as docs, where each kind of doc is published, and what needs you (a revoked token, a page no longer shared, a page changed in Notion)", options: &[REPO], result: "{connection: {state, workspace, integration, pages, databases}, sources, docs: [{path, title, url, state}], kinds: [{kind, on, place, docs, published}], published: [{path, url, state}], issue}", example: "threadline notion status --json" },
    Cmd { name: "notion search", group: "Agents", usage: "threadline notion search [<words>]", about: "Pages and databases shared with the Notion integration that match the words. Read-only", options: &[], result: "{items: [{id, kind, title, url, edited}], next}", example: "threadline notion search runbook" },
    Cmd { name: "notion read", group: "Agents", usage: "threadline notion read <doc path | page id | Notion link>", about: "A Notion page as Markdown: the copy kept here when the page is read as a doc, else straight from Notion. Read-only", options: &[REPO], result: "{title, url, path, markdown}", example: "threadline notion read threadline/notion/team-handbook-1f2e3d4c.md" },
    Cmd { name: "notion publish", group: "Agents", usage: "threadline notion publish [<doc path>…] [--dry-run | --confirm]", about: "What publishing docs to Notion would create and update, per doc, with block counts and destinations. Nothing is written without --confirm; only kinds switched on in Settings → Notion go out, and pages are edited in place", options: &[opt("dry-run", None, "Print the plan and stop"), opt("confirm", None, "Publish the plan and wait for it"), REPO], result: "{items: [{path, title, kind, action, blocks, requests, place, url, note}], creates, updates, unchanged, skipped, issue}; with --confirm the Notion status with last_publish: {created, updated, failed}", example: "threadline notion publish --dry-run" },
    Cmd { name: "docs ask", group: "Agents", usage: "threadline docs ask \"<question>\"", about: "Ask a question of the repository's docs, generated reference, wiki, rules, decisions and code. The passages are found by full-text search on this Mac, and the agent answers from them only, citing each as [n] with its file and line. Exit 1 when nothing in the docs or code answers it. Outside a feature, `threadline ask` does the same", options: &[opt("passages", None, "Skip the agent and list the ranked passages"), opt("timeout", Some("<s>"), "Stop waiting for the agent after this many seconds (default 180; exit 124)"), REPO], result: "{id, question, state, answer, cited, passages: [{n, source, path, title, heading, anchor, start, end, snippet}], not_found, agent, no_agent}", example: "threadline docs ask \"how are refunds limited?\" --json" },
    Cmd { name: "docs export", group: "Agents", usage: "threadline docs export <folder> [--tool starlight|docusaurus|mkdocs]", about: "Write the repository's docs (hand-written, generated reference and wiki) as a static site for Starlight, Docusaurus or MkDocs into a folder: pages with front matter, a sidebar grouped by purpose, links between pages kept, Mermaid diagrams kept, and a preview.html that needs nothing installed. Nothing is built or deployed", options: &[opt("tool", Some("<name>"), "starlight (default), docusaurus or mkdocs"), REPO], result: "{tool, dir, files, pages, bytes, commands}", example: "threadline docs export ../site --tool mkdocs" },
    Cmd { name: "release-notes", group: "Features", usage: "threadline release-notes [--since <tag>] [--write]", about: "Draft release notes from what shipped since the last tag: shipped features, collected work that landed and other commits, grouped as Added, Changed and Fixed in the style CHANGELOG.md already uses (Keep a Changelog, conventional, or its own)", options: &[opt("since", Some("<tag>"), "Start after this tag or commit instead of the newest tag"), opt("write", None, "Put the notes under Unreleased in CHANGELOG.md; without it nothing is written"), REPO], result: "{since, style, items: [{kind, text, from}], text, path, exists}", example: "threadline release-notes --since v1.2.0" },
    Cmd { name: "docs check", group: "Agents", usage: "threadline docs check [FEAT-n]", about: "Check the docs: paragraphs pinned to code that changed, broken links and anchors, references to files and symbols that are gone, and the style in threadline/config.json (docs_style). With a feature, only what its change touches, read from its folder. Exit 1 on errors", options: &[opt("strict", None, "Also exit 1 on style warnings"), REPO], result: "{findings: [{doc, line, rule, level, message, pin}], errors, warnings, docs, pins}", example: "threadline docs check --strict" },
    Cmd { name: "context", group: "Agents", usage: "threadline context [<area | path | issue key | words>]", about: "One briefing for an agent: the rules that apply (most specific first), linked docs, recent changes, decisions, open work and failing checks. No query covers the whole repository", options: &[opt("budget", Some("<tokens>"), "Cut the briefing to about this many tokens (default 1200); the least specific parts go first"), REPO], result: "{query, target: {kind, label, paths, area}, rules: [{path, title, layer, kind, fit, lines}], docs: [{path, title, summary, stale}], changes: [{sha, subject, files}], decisions, threads, open, failing, budget, tokens, trimmed}", example: "threadline context billing --budget 800" },
    Cmd { name: "check-rules", group: "Agents", usage: "threadline check-rules [--hook pre-commit|commit-msg|pre-push] [<message file>]", about: "Run the rule checks the repository enforces (threadline/checks.json) on a commit, a push, or a branch in CI. Exit 1 names each broken rule and its file. People can let one run through with THREADLINE_OVERRIDE=<check id> (logged); agents can't", options: &[opt("hook", Some("<name>"), "The git hook calling it; without it, the branch is checked against --from as CI does"), opt("from", Some("<base>"), "Without --hook: compare with this (default: the upstream, or origin/$GITHUB_BASE_REF)"), REPO], result: "{stage, checks, violations: [{check, rule, file, reason, overridden}]}", example: "threadline check-rules --from origin/main" },
    Cmd { name: "rules", group: "Agents", usage: "threadline rules", about: "The repository's agent rule files by layer (global, team, personal), with their key rules and where they apply", options: &[REPO], result: "{files: [{path, layer, kind, title, rules, links, applies, areas}], findings, asks, …}", example: "threadline rules --json" },
    Cmd { name: "tools", group: "Agents", usage: "threadline tools [servers|skills]", about: "Every agent's MCP servers (and which agents have each) and installed skills on this Mac; read-only", options: &[REPO], result: "{agents: [{id, name, found, config}], servers: [{name, scope, transport, command, args, url, env, secrets, agents}], skills: [{name, description, agent, scope, path, files, scripts}]}", example: "threadline tools servers --json" },
    Cmd { name: "tidy", group: "Features", usage: "threadline tidy", about: "Clean-ups of the map and docs index the agent proposed, waiting for review", options: &[REPO], result: "{proposals: [{id, group, change, reason, subject, before, after}], running, ran_ms, note}", example: "threadline tidy --json" },
    Cmd { name: "tidy run", group: "Features", usage: "threadline tidy run", about: "Ask the agent (read-only) for clean-ups of the map and docs index; nothing changes until accepted", options: &[opt("wait", None, "Wait for the agent and list what it proposed"), opt("timeout", Some("<s>"), "Stop waiting after this many seconds (exit 124)"), REPO], result: "The same as tidy", example: "threadline tidy run --wait" },
    Cmd { name: "tidy accept", group: "Features", usage: "threadline tidy accept <id>… | --all", about: "Apply proposals (an id or its first 6+ characters) and commit them", options: &[opt("all", None, "Every proposal waiting"), REPO], result: "{applied, skipped, view}", example: "threadline tidy accept 3f2a9c --json" },
    Cmd { name: "tidy reject", group: "Features", usage: "threadline tidy reject <id>…", about: "Turn proposals down for good", options: &[REPO], result: "The same as tidy", example: "threadline tidy reject 3f2a9c" },
    Cmd {
        name: "search",
        group: "Features",
        usage: "threadline search <words or \"a phrase\">",
        about: "Full-text search over every agent session of the repository (what was asked, what agents said, tool calls), grouped by session",
        options: &[
            opt("all", None, "Every repository opened lately"),
            opt("agent", Some("claude|codex"), "Only this agent"),
            opt("role", Some("user|agent|tool"), "Only what you asked, what the agent said, or tool calls"),
            opt("since", Some("7d|2026-12-01"), "Only messages after this"),
            opt("until", Some("7d|2026-12-01"), "Only messages before this"),
            opt("limit", Some("<n>"), "Sessions per page (20 by default, 50 at most)"),
            opt("cursor", Some("<next>"), "The next page: `next` of the page before"),
            opt("no-wait", None, "Answer with what is indexed so far instead of waiting for new session files"),
            opt("rebuild", None, "Empty the index first, so the session files are read again"),
            REPO,
        ],
        result: "{hits: [{repo, repo_name, agent, id, title, cwd, branch, updated_ms, matches, messages: [{n, role, at_ms, parts: [{text, hit}]}], feature, thread}], next, sessions, indexing}",
        example: "threadline search \"free shipping\" --role user --since 30d --json",
    },
    Cmd { name: "domains", group: "Features", usage: "threadline domains", about: "A backend's domain map: areas of domains with endpoint, table, doc and recent-commit counts, read from the code", options: &[REPO], result: "{kind, exists, scanning, frameworks, areas: [{name, domains: [{id, name, dirs, endpoints, tables, jobs, files, tests, docs, covered, coverable, commits, fresh}]}], endpoints, tables}", example: "threadline domains --json" },
    Cmd { name: "domains show", group: "Features", usage: "threadline domains show <id>", about: "One domain: 100 endpoints a page with handler file and line, tables with relations, jobs, docs, recent work and tests", options: &[opt("find", Some("<text>"), "Only endpoints whose path, handler or file has this text"), opt("method", Some("GET|POST|…"), "Only this HTTP method"), opt("offset", Some("<n>"), "Start from this endpoint"), REPO], result: "{card, endpoints: {items: [{method, path, file, line, handler, auth, request, response}], matching, total, methods}, tables, uses, used_by, jobs, calls, docs, work, threads, tests}", example: "threadline domains show orders --method POST --json" },
    Cmd { name: "domains find", group: "Features", usage: "threadline domains find <text>", about: "Domains by name, endpoints by path (GET /orders narrows to a method) and tables by name", options: &[REPO], result: "[{kind, domain, label, method, path, file, line}]", example: "threadline domains find /orders/{id}" },
    Cmd { name: "endpoint", group: "Features", usage: "threadline endpoint [METHOD] <path>", about: "Find an endpoint by its path: handler file and line, guards, request and response models, docs that mention it, and the screens of connected repositories that call it", options: &[opt("method", Some("GET|POST|…"), "When several methods share the path"), REPO], result: "{endpoint, domain, domain_name, models: [{name, role, file, line}], docs, callers: [{repo, name, screen, file, line}]}, or the matches when several fit", example: "threadline endpoint POST /orders --json" },
    Cmd { name: "impact", group: "Features", usage: "threadline impact [<ref>]", about: "What a change reaches in the connected repositories: endpoints it removes, moves or changes with the screens that call each, and calls that reach no endpoint. The working folder against the default branch, or a branch, a commit or base..head. Exits 1 when a screen or module is affected", options: &[opt("feature", Some("FEAT-n"), "A feature's change instead"), opt("thread", Some("<id>"), "A collected thread's commits instead"), REPO], result: "{base, changes: [{kind, method, path, detail, file, line, callers: [{repo, name, screen, file, line}]}], broken: [{method, path, backend, caller}], screens, checked, scanning, applies}", example: "threadline impact origin/feat/orders --json" },
    Cmd { name: "threads", group: "Features", usage: "threadline threads", about: "Work collected outside Threadline: agent sessions, commits and pull requests grouped by issue key, branch or pull request", options: &[REPO], result: "[{id, kind, title, issue_key, issue_url, branches, state, sessions, prs, commits, areas, started_ms, updated_ms, adopted}]", example: "threadline threads --json" },
    Cmd { name: "threads find", group: "Features", usage: "threadline threads find <issue key | #pr | url | text>", about: "Collected threads for an issue key, a pull request number or address, or text in a title or branch", options: &[REPO], result: "The same as threads", example: "threadline threads find ENG-482" },
    Cmd { name: "threads show", group: "Features", usage: "threadline threads show <id | issue key | #pr>", about: "One collected thread: its sessions with what was asked, commits, pull requests, changed folders and timeline", options: &[REPO], result: "{thread, commits, prompts: [{session, prompts}], timeline}", example: "threadline threads show ENG-482 --json" },
    Cmd {
        name: "report",
        group: "Features",
        usage: "threadline report [this-week | last-week | since-last]",
        about: "What was done, what is in progress and what is next, by issue key, feature or thread, written from the repository's features and collected work with no agent. Prints Markdown",
        options: &[opt("from", Some("<yyyy-mm-dd>"), "Start of a range of your own (local day)"), opt("to", Some("<yyyy-mm-dd>"), "Its last day; today when left out"), opt("all", None, "Every repository in the sidebar"), opt("plain", None, "Plain text instead of Markdown"), opt("mark", None, "Remember where it ended, for since-last"), REPO],
        result: "{title, from_ms, to_ms, repos, done: [{key, title, summary, prs, commits, areas, files, repo}], doing, next: [{key, title, why, repo}], numbers, markdown, text, empty}",
        example: "threadline report last-week --all",
    },
    Cmd { name: "ci", group: "Features", usage: "threadline ci [<pr number | #pr | url | branch>]", about: "Remote CI of a pull request: its checks and, when one failed, the failing step, the failed tests and the end of its log (exit 1 when it failed). Without a pull request: the one of the branch you are on, else your open pull requests", options: &[REPO], result: "{pr: {number, title, url, branch, head, state, checks, review, merge_state}, logs: [{job, step, tests, lines}], prompt}", example: "threadline ci 214" },
    Cmd { name: "live", group: "Features", usage: "threadline live -- <command>", about: "Serve the JPEG frames a command writes as a live stream for the run panel", options: &[], result: "null", example: "threadline live -- node e2e/run.mjs cart" },
    Cmd { name: "folder", group: "Folders and terminals", usage: "threadline folder [FEAT-n]", about: "Feature folder, branch and base commit", options: &[REPO], result: "{id, folder, branch, base, exists, kept}", example: "threadline folder FEAT-3 --json" },
    Cmd { name: "diff", group: "Folders and terminals", usage: "threadline diff [FEAT-n]", about: "The feature's changes as a patch, new files included", options: &[REPO], result: "{patch}", example: "threadline diff FEAT-4 | git apply" },
    Cmd { name: "ports", group: "Folders and terminals", usage: "threadline ports [FEAT-n]", about: "Listening TCP ports of what the repository's features run, with who started each and ports two features want", options: &[opt("all", None, "Every repository"), REPO], result: "{items: [{port, host, url, pid, process, command, repo, repo_name, feature, title, started_by, starter, owner, uptime_s}], conflicts: [{port, parties: [{repo, feature, claim}]}], available, sampled_ms}", example: "threadline ports --json | jq -r '.result.items[0].url'" },
    Cmd { name: "terminals list", group: "Folders and terminals", usage: "threadline terminal list [FEAT-n]", about: "Terminals open in the feature's folder; * marks the focused pane", options: &[REPO], result: "[{pane, tab, kind, title, state, focused}]", example: "threadline terminal list FEAT-3 --json" },
    Cmd { name: "terminals create", group: "Folders and terminals", usage: "threadline terminal create [FEAT-n]", about: "A new shell tab in the feature folder (also: open)", options: &[opt("agent", Some("claude|codex"), "Open an agent instead of a shell"), opt("title", Some("<text>"), "Name the pane"), REPO], result: "{pane}", example: "threadline terminal create FEAT-3 --title \"dev server\"" },
    Cmd { name: "terminals open", group: "Folders and terminals", usage: "threadline terminal open [FEAT-n]", about: "The same as create", options: &[opt("agent", Some("claude|codex"), "Open an agent instead of a shell"), opt("title", Some("<text>"), "Name the pane"), REPO], result: "{pane}", example: "threadline terminal open FEAT-3" },
    Cmd { name: "terminals split", group: "Folders and terminals", usage: "threadline terminal split [<pane>] [right|down]", about: "Split a pane (the focused one by default) and start a shell in the new half", options: &[opt("agent", Some("claude|codex"), "Start an agent instead of a shell"), TERM_FEATURE, REPO], result: "{pane}", example: "threadline terminal split down" },
    Cmd { name: "terminals read", group: "Folders and terminals", usage: "threadline terminal read <pane>", about: "What a terminal shows, as plain text with secrets masked", options: &[opt("lines", Some("<n>"), "The last n lines (default 200, at most 2000)"), opt("after", Some("<bytes>"), "Only output past this byte count (`end` from send or read)"), REPO], result: "{text, running, exit_code, end}", example: "threadline terminal read <pane> --lines 50" },
    Cmd { name: "terminals send", group: "Folders and terminals", usage: "threadline terminal send <pane> \"<text>\"", about: "Types the text and Enter (at most 16 KB); prints where the output stood, for wait --after", options: &[opt("no-enter", None, "Don't press Enter"), REPO], result: "{pane, end}", example: "threadline terminal send <pane> \"npm test\"" },
    Cmd {
        name: "terminals wait",
        group: "Folders and terminals",
        usage: "threadline terminal wait <pane>",
        about: "Wait until a terminal prints text, its program ends, or it goes quiet (exit 124 on timeout, 1 when the program ended first)",
        options: &[
            opt("text", Some("<text>"), "Text that must show"),
            opt("exit", None, "Wait for the program to end"),
            opt("idle", Some("<s>"), "Wait until nothing was printed for this long (default 2 when nothing else is asked)"),
            opt("after", Some("<bytes>"), "Only look at output past this byte count"),
            opt("timeout", Some("<s>"), "Stop waiting after this many seconds (default 60)"),
            opt("lines", Some("<n>"), "Print the last n lines (default 200)"),
            REPO,
        ],
        result: "{pane, reason: text|exit|idle|exited|timeout, text, running, exit_code, end}",
        example: "threadline terminal wait <pane> --after 412 --text \"passed\" --timeout 120",
    },
    Cmd { name: "terminals rename", group: "Folders and terminals", usage: "threadline terminal rename <pane> \"<title>\"", about: "Name a pane; no title shows what runs in it again", options: &[TERM_FEATURE, REPO], result: "{pane, title}", example: "threadline terminal rename <pane> \"dev server\"" },
    Cmd { name: "terminals close", group: "Folders and terminals", usage: "threadline terminal close <pane>", about: "Close a pane and stop what runs in it", options: &[TERM_FEATURE, REPO], result: "{closed, left}", example: "threadline terminal close <pane>" },
    Cmd { name: "browser open", group: "Browser", usage: "threadline browser open [url]", about: "Start the feature's headless browser and open the URL, else its preview (started if needed)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser open localhost:3000" },
    Cmd { name: "browser goto", group: "Browser", usage: "threadline browser goto <url>", about: "Go to an address in the current tab", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser goto /cart" },
    Cmd { name: "browser back", group: "Browser", usage: "threadline browser back", about: "Go back (also: forward, reload)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser back" },
    Cmd { name: "browser forward", group: "Browser", usage: "threadline browser forward", about: "Go forward", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser forward" },
    Cmd { name: "browser reload", group: "Browser", usage: "threadline browser reload", about: "Reload the page", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser reload" },
    Cmd { name: "browser snapshot", group: "Browser", usage: "threadline browser snapshot", about: "The page as an accessibility tree with element refs (e1, e2…) to act on", options: &[opt("interactive", None, "Only controls and headings"), FEATURE, REPO], result: "{text, data}", example: "threadline browser snapshot --interactive" },
    Cmd { name: "browser click", group: "Browser", usage: "threadline browser click <ref|selector>", about: "Click an element by ref from the snapshot, or by CSS selector", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser click e3" },
    Cmd { name: "browser hover", group: "Browser", usage: "threadline browser hover <ref|selector>", about: "Move the mouse over an element", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser hover e3" },
    Cmd { name: "browser fill", group: "Browser", usage: "threadline browser fill <ref|selector> \"<value>\"", about: "Clear a field and type the value (or pick the option of a select box)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser fill e1 ada@example.com" },
    Cmd { name: "browser type", group: "Browser", usage: "threadline browser type [<ref>] \"<text>\"", about: "Type at the focused element, or into the ref, without clearing it", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser type e2 \"milk\"" },
    Cmd { name: "browser select", group: "Browser", usage: "threadline browser select <ref|selector> \"<option>\"", about: "Pick an option of a select box by its label or value", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser select e4 Pro" },
    Cmd { name: "browser press", group: "Browser", usage: "threadline browser press <key> [<ref>]", about: "Press a key or chord: Enter, Tab, Escape, ArrowDown, Meta+a", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser press Enter" },
    Cmd { name: "browser scroll", group: "Browser", usage: "threadline browser scroll [down|up] [px] | <ref>", about: "Scroll the page, or bring an element into view", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser scroll down 800" },
    Cmd { name: "browser screenshot", group: "Browser", usage: "threadline browser screenshot [path]", about: "Save a PNG of the page and print where", options: &[opt("full", None, "The whole page, not just the window"), FEATURE, REPO], result: "{text, data}", example: "threadline browser screenshot /tmp/cart.png" },
    Cmd { name: "browser console", group: "Browser", usage: "threadline browser console", about: "What the page logged, newest last", options: &[opt("errors", None, "Only errors"), opt("clear", None, "Empty it after reading"), FEATURE, REPO], result: "{text, data}", example: "threadline browser console --errors" },
    Cmd { name: "browser network", group: "Browser", usage: "threadline browser network", about: "Requests that failed or answered 4xx/5xx", options: &[opt("clear", None, "Empty it after reading"), FEATURE, REPO], result: "{text, data}", example: "threadline browser network" },
    Cmd { name: "browser wait", group: "Browser", usage: "threadline browser wait --text <t> | --gone <t> | --selector <css> | --url <part> | --navigation", about: "Wait until the page shows it (exit 1 after --timeout, default 10 s)", options: &[opt("text", Some("<text>"), "Text to appear"), opt("gone", Some("<text>"), "Text to go away"), opt("selector", Some("<css>"), "A visible element"), opt("url", Some("<part>"), "An address containing this"), opt("navigation", None, "The next page load"), opt("timeout", Some("<s>"), "Seconds, at most 60"), FEATURE, REPO], result: "{text, data}", example: "threadline browser wait --text \"Saved\"" },
    Cmd { name: "browser tabs", group: "Browser", usage: "threadline browser tabs", about: "The open tabs; * marks the current one", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser tabs" },
    Cmd { name: "browser tab", group: "Browser", usage: "threadline browser tab new [url] | switch <n> | close [n]", about: "Open, switch to or close a tab", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser tab switch 2" },
    Cmd { name: "browser eval", group: "Browser", usage: "threadline browser eval \"<js>\"", about: "Run JavaScript in the page and print the result; only on localhost or the preview", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser eval \"document.title\"" },
    Cmd { name: "browser notes", group: "Browser", usage: "threadline browser notes [resolve <n>… | reopen <n>…]", about: "Notes the person pinned to elements of the running app and hasn't sent yet: selector, source file, picture. resolve marks one done", options: &[opt("all", None, "Sent and resolved notes too"), FEATURE, REPO], result: "{notes, unsent}", example: "threadline browser notes resolve 2" },
    Cmd { name: "browser close", group: "Browser", usage: "threadline browser close", about: "Close the feature's browser", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser close" },
    Cmd { name: "browser dblclick", group: "Browser", usage: "threadline browser dblclick <ref|selector>", about: "Double-click an element", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser dblclick e3" },
    Cmd { name: "browser check", group: "Browser", usage: "threadline browser check|uncheck <ref|selector>", about: "Tick or untick a checkbox, radio or switch (nothing if it already is)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser check e6" },
    Cmd { name: "browser uncheck", group: "Browser", usage: "threadline browser uncheck <ref|selector>", about: "Untick a checkbox or switch", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser uncheck e6" },
    Cmd { name: "browser focus", group: "Browser", usage: "threadline browser focus <ref|selector>", about: "Put the focus on an element", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser focus e1" },
    Cmd { name: "browser clear", group: "Browser", usage: "threadline browser clear <ref|selector>", about: "Empty a field", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser clear e1" },
    Cmd { name: "browser drag", group: "Browser", usage: "threadline browser drag <from> <to>", about: "Drag one element onto another (HTML drag and drop or pointer drags)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser drag e4 e9" },
    Cmd { name: "browser upload", group: "Browser", usage: "threadline browser upload <ref> <file>…", about: "Put files on a file input, or on the picker a button opens", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser upload e5 ./receipt.pdf" },
    Cmd { name: "browser download", group: "Browser", usage: "threadline browser download [<ref>] [--to <folder>]", about: "Click and save what downloads; with only --to, where downloads go", options: &[opt("to", Some("<folder>"), "Download folder"), FEATURE, REPO], result: "{text, data}", example: "threadline browser download e8 --to ./out" },
    Cmd { name: "browser get", group: "Browser", usage: "threadline browser get text|html|value|attr|box <ref> [attr] | url | title", about: "Read an element's text, HTML, value, attribute or box, or the page's address and title", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser get attr e3 href" },
    Cmd { name: "browser is", group: "Browser", usage: "threadline browser is visible|enabled|checked|focused|editable <ref>", about: "Ask about an element's state (data.value is true or false)", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser is enabled e2" },
    Cmd { name: "browser find", group: "Browser", usage: "threadline browser find role|text|label|placeholder|testid <value>", about: "Find elements and give them refs, without a whole snapshot", options: &[opt("name", Some("<text>"), "With role: the accessible name contains this"), FEATURE, REPO], result: "{text, data}", example: "threadline browser find role button --name Save" },
    Cmd { name: "browser highlight", group: "Browser", usage: "threadline browser highlight <ref|selector>", about: "Outline an element in the live picture for 3 s, to show the person", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser highlight e3" },
    Cmd { name: "browser mouse", group: "Browser", usage: "threadline browser mouse move|down|up|click <x> <y> | wheel <dy> [dx]", about: "Drive the mouse at page coordinates", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser mouse click 640 120" },
    Cmd { name: "browser device", group: "Browser", usage: "threadline browser device [<preset>] [--width --height --dpr --touch --ua]", about: "Emulate a phone or tablet (iphone-16, pixel-9, ipad-air…), or desktop; alone, show it", options: &[opt("width", Some("<px>"), "Viewport width"), opt("height", Some("<px>"), "Viewport height"), opt("dpr", Some("<n>"), "Pixel density"), opt("touch", None, "Touch events"), opt("ua", Some("<text>"), "User agent"), FEATURE, REPO], result: "{text, data}", example: "threadline browser device iphone-16" },
    Cmd { name: "browser offline", group: "Browser", usage: "threadline browser offline on|off", about: "Cut the page off the network, or bring it back", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser offline on" },
    Cmd { name: "browser media", group: "Browser", usage: "threadline browser media dark|light|reduce|no-preference|reset", about: "Emulate the colour scheme and reduced motion", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser media dark reduce" },
    Cmd { name: "browser set", group: "Browser", usage: "threadline browser set device|offline|media|headers|credentials|downloads …", about: "Headers ('{\"k\":\"v\"}') and HTTP sign-in (user password, or --password-stdin) go to the keychain for the profile and are never logged; --clear removes them", options: &[opt("clear", None, "Remove the headers or sign-in"), opt("password-stdin", None, "Read the password from standard input"), FEATURE, REPO], result: "{text, data}", example: "threadline browser set headers '{\"X-Team\":\"blue\"}'" },
    Cmd { name: "browser clipboard", group: "Browser", usage: "threadline browser clipboard [read] | write <text>", about: "The page's own clipboard; your Mac's clipboard is never read or written", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser clipboard write \"ABC-123\"" },
    Cmd { name: "browser dialog", group: "Browser", usage: "threadline browser dialog accept [text] | dismiss", about: "Answer the alert, confirm or prompt the page opened", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser dialog accept" },
    Cmd { name: "browser storage", group: "Browser", usage: "threadline browser storage local|session get <key> | set <key> <value> | remove <key> | clear | list", about: "localStorage and sessionStorage; only on localhost or the preview", options: &[FEATURE, REPO], result: "{text, data}", example: "threadline browser storage local get cart" },
    Cmd { name: "browser profile", group: "Browser", usage: "threadline browser profile list | create <name> | use <name> | clone <new> [--from <name>] | delete <name>", about: "The repository's browser profiles, each with its own sign-ins; default is the feature's own", options: &[opt("from", Some("<name>"), "Profile to copy (default: the current one)"), FEATURE, REPO], result: "{text, data}", example: "threadline browser profile use admin" },
    Cmd { name: "device list", group: "Device", usage: "threadline device list", about: "Simulators, emulators and devices this Mac sees, and which one the feature is attached to", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device list" },
    Cmd { name: "device attach", group: "Device", usage: "threadline device attach [name or id]", about: "Attach a booted device (the only booted one by default); agents never boot one", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device attach \"iPhone 17 Pro\"" },
    Cmd { name: "device detach", group: "Device", usage: "threadline device detach", about: "Let go of the device; it keeps running", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device detach" },
    Cmd { name: "device snapshot", group: "Device", usage: "threadline device snapshot", about: "The screen as an accessibility tree with element refs (e1, e2…) to tap", options: &[opt("interactive", None, "Only controls"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device snapshot --interactive" },
    Cmd { name: "device tap", group: "Device", usage: "threadline device tap <ref | label | x y>", about: "Tap an element by ref or exact label, or a 0..1 position from the top left", options: &[opt("hold", Some("<ms>"), "Hold this long (a long press)"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device tap e3" },
    Cmd { name: "device press", group: "Device", usage: "threadline device press <ref | label | x y>", about: "A long press (0.8 s unless --hold says otherwise)", options: &[opt("hold", Some("<ms>"), "How long to hold"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device press 0.5 0.5" },
    Cmd { name: "device swipe", group: "Device", usage: "threadline device swipe <x1> <y1> <x2> <y2>", about: "Swipe between two 0..1 positions", options: &[opt("duration", Some("<ms>"), "How long the swipe takes (default 300)"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device swipe 0.5 0.8 0.5 0.2" },
    Cmd { name: "device type", group: "Device", usage: "threadline device type \"<text>\"", about: "Type at the focused field", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device type \"12.50\"" },
    Cmd { name: "device button", group: "Device", usage: "threadline device button <name>", about: "Press home, lock, enter or backspace; on Android also back, recents, volume_up, volume_down", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device button home" },
    Cmd { name: "device rotate", group: "Device", usage: "threadline device rotate [portrait|landscape]", about: "Turn the device (Android; a simulator can't be turned from the command line)", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device rotate landscape" },
    Cmd { name: "device open", group: "Device", usage: "threadline device open <url>", about: "Open a web address or an app deep link", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device open pocket://budget/3" },
    Cmd { name: "device install", group: "Device", usage: "threadline device install <path>", about: "Install a built .app or .apk and start it when its id can be read", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device install ios/build/Pocket.app" },
    Cmd { name: "device launch", group: "Device", usage: "threadline device launch <app id>", about: "Start an installed app by bundle id or package name", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device launch com.acme.pocket" },
    Cmd { name: "device screenshot", group: "Device", usage: "threadline device screenshot [path]", about: "Save a picture of the screen and print where", options: &[DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device screenshot /tmp/budget.png" },
    Cmd { name: "device record", group: "Device", usage: "threadline device record [path]", about: "Record the screen to an .mp4", options: &[opt("seconds", Some("<n>"), "How long (default 5, at most 30)"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device record /tmp/flow.mp4 --seconds 8" },
    Cmd { name: "device wait", group: "Device", usage: "threadline device wait --text <t> | --gone <t>", about: "Wait until text shows on screen or goes away (exit 1 after --timeout, default 10 s)", options: &[opt("text", Some("<text>"), "Text to appear"), opt("gone", Some("<text>"), "Text to go away"), opt("timeout", Some("<s>"), "Seconds, at most 60"), DEVICE_FEATURE, REPO], result: "{text, data}", example: "threadline device wait --text \"Saved\"" },
    Cmd { name: "workers", group: "Orchestration", usage: "threadline workers [FEAT-n]", about: "The workers of a lead, with the lead's log", options: &[REPO], result: "{lead, workers, log}", example: "threadline workers FEAT-3 --json" },
    Cmd {
        name: "wait",
        group: "Orchestration",
        usage: "threadline wait FEAT-n…",
        about: "Until all settle or one asks; --checks or --map <screen> to wait for those",
        options: &[
            opt("until", Some("done|working|needs-you|failed|settled"), "What to wait for (default settled)"),
            opt("any", None, "Return when any one matches"),
            opt("checks", None, "Wait for the feature's checks"),
            opt("map", Some("<screen>"), "Wait for a map screen's journeys"),
            opt("timeout", Some("<s>"), "Stop waiting after this many seconds (exit 124)"),
            REPO,
        ],
        result: "{met, timed_out, features: [{id, state, question}]}",
        example: "threadline wait FEAT-4 FEAT-5 --timeout 540",
    },
    Cmd { name: "ask", group: "Orchestration", usage: "threadline ask \"<question>\"", about: "Ask your lead or the person; waits for the answer (exit 3 when none came)", options: &[opt("timeout", Some("<s>"), "How long to wait (default 600)")], result: "{answer}", example: "threadline ask \"Reuse the coupon field?\"" },
    Cmd { name: "reply", group: "Orchestration", usage: "threadline reply FEAT-n \"<answer>\"", about: "Answer what a feature's agent asked", options: &[REPO], result: "The feature", example: "threadline reply FEAT-4 \"Use the coupon field\"" },
    Cmd { name: "note", group: "Orchestration", usage: "threadline note \"<text>\"", about: "Add a line to the lead's log", options: &[REPO], result: "null", example: "threadline note \"API done\"" },
    Cmd { name: "orchestration inbox", group: "Orchestration", usage: "threadline orchestration inbox [FEAT-n]", about: "Messages to and from this feature in its lead's mailbox; marks them read", options: &[opt("peek", None, "Don't mark them read"), REPO], result: "{id, lead, unread, mail: [{seq, from, to, kind, text, delivery, read}]}", example: "threadline orchestration inbox" },
    Cmd { name: "orchestration ask", group: "Orchestration", usage: "threadline orchestration ask \"<question>\"", about: "Ask your lead (or --to a worker) and wait for its reply (exit 3 when none came)", options: &[opt("to", Some("FEAT-n"), "Who to ask (default: your lead)"), opt("timeout", Some("<s>"), "How long to wait (default 600)"), REPO], result: "{mail, answer}", example: "threadline orchestration ask \"Which table holds refunds?\"" },
    Cmd { name: "orchestration report", group: "Orchestration", usage: "threadline orchestration report \"<progress>\"", about: "Tell your lead how far you got; it wakes the lead", options: &[REPO], result: "{seq, to, kind, delivery}", example: "threadline orchestration report \"API done, starting tests\"" },
    Cmd { name: "orchestration reply", group: "Orchestration", usage: "threadline orchestration reply FEAT-n \"<answer>\"", about: "Answer what a teammate asked; straight to it when it waits", options: &[REPO], result: "{seq, to, kind, delivery}", example: "threadline orchestration reply FEAT-4 \"Use the refunds table\"" },
    Cmd { name: "orchestration send", group: "Orchestration", usage: "threadline orchestration send FEAT-n \"<message>\"", about: "Message the lead or a worker, Claude Code or Codex; it reaches its session now or on its next turn", options: &[REPO], result: "{seq, to, kind, delivery}", example: "threadline orchestration send FEAT-5 \"Rebase on FEAT-4's result\"" },
    Cmd { name: "orchestration gate", group: "Orchestration", usage: "threadline orchestration gate \"<what needs deciding>\"", about: "Stop for a decision only the person can make; waits for it (exit 3 when none came)", options: &[opt("options", Some("\"A|B\""), "The choices, split by |"), opt("timeout", Some("<s>"), "How long to wait (default 600)"), REPO], result: "{gate, choice}", example: "threadline orchestration gate \"Drop the old column?\" --options \"Drop it|Keep it\"" },
    Cmd { name: "attempts", group: "Orchestration", usage: "threadline attempts [FEAT-n]", about: "Best-of-N attempts of a feature, side by side, and the recommendation", options: &[REPO], result: "{lead, groups: [{group, task, attempts: [{id, agent, model, state, files, added, removed, checks, said, winner, kept}], review, closed, winner}]}", example: "threadline attempts FEAT-3 --json" },
    Cmd {
        name: "attempts start",
        group: "Orchestration",
        usage: "threadline attempts start [FEAT-n]",
        about: "Run the same task on 2–4 attempts at once, each in its own folder",
        options: &[opt("agents", Some("claude,codex[:model],…"), "One attempt per entry (default claude,codex)"), opt("prompt", Some("<text>"), "The task (default: the spec)"), REPO],
        result: "The same as attempts",
        example: "threadline attempts start FEAT-3 --agents claude,codex,codex:o3",
    },
    Cmd { name: "attempts diff", group: "Orchestration", usage: "threadline attempts diff FEAT-a", about: "One attempt's changes as a patch", options: &[REPO], result: "{patch}", example: "threadline attempts diff FEAT-5" },
    Cmd { name: "attempts compare", group: "Orchestration", usage: "threadline attempts compare [FEAT-n]", about: "A read-only agent compares the finished attempts and recommends one, with reasons", options: &[opt("agent", Some("claude|codex"), "Which agent compares"), opt("wait", None, "Wait for its recommendation"), opt("timeout", Some("<s>"), "Stop waiting after this many seconds (exit 124)"), REPO], result: "The same as attempts", example: "threadline attempts compare FEAT-3 --wait" },
    Cmd { name: "attempts pick", group: "Orchestration", usage: "threadline attempts pick FEAT-a", about: "Keep this attempt: its changes go into the feature; other attempts' folders are removed", options: &[opt("keep", Some("FEAT-b,FEAT-c"), "Keep these attempts' folders too"), REPO], result: "The same as attempts", example: "threadline attempts pick FEAT-5 --keep FEAT-6" },
    Cmd { name: "attempts drop", group: "Orchestration", usage: "threadline attempts drop [FEAT-n]", about: "Drop every attempt and remove their folders", options: &[opt("keep", Some("FEAT-b,FEAT-c"), "Keep these attempts' folders"), REPO], result: "The same as attempts", example: "threadline attempts drop FEAT-3" },
    Cmd {
        name: "handoff",
        group: "Orchestration",
        usage: "threadline handoff [FEAT-n] --to codex",
        about: "Hand the work to another agent, or a fresh session, in the same folder with a written note",
        options: &[
            opt("to", Some("claude|codex"), "The agent that takes over (default: a fresh session of the same one)"),
            opt("note", Some("<text>"), "The note to start with (default: the drafted one)"),
            opt("note-file", Some("<path>"), "Read the note from a file"),
            opt("draft", None, "Print the drafted note and change nothing"),
            opt("keep-running", None, "Let a running agent finish its turn first instead of stopping it"),
            REPO,
        ],
        result: "The feature; with --draft, {from, to, note, running, limited}",
        example: "threadline handoff FEAT-3 --to codex --draft > note.md && threadline handoff FEAT-3 --to codex --note-file note.md",
    },
    Cmd { name: "guide", group: "Agents", usage: "threadline guide", about: "The operating manual for agents (docs/agents.md)", options: &[], result: "The manual as a string", example: "threadline guide" },
    Cmd { name: "mcp", group: "Agents", usage: "threadline mcp", about: "An MCP server on stdin/stdout for Claude Code, Codex, Cursor and other agents", options: &[], result: "Speaks MCP; prints nothing else", example: "claude mcp add threadline -- threadline mcp" },
    Cmd { name: "help", group: "Agents", usage: "threadline help [<command>]", about: "This list, or one command's options (--json for the machine-readable reference)", options: &[], result: "{version, commands: [{name, usage, about, options, result, example}], errors}", example: "threadline help ship --json" },
    Cmd { name: "daemon status", group: "Other", usage: "threadline daemon status", about: "Whether the background service runs, and its socket", options: &[], result: "{version, running}", example: "threadline daemon status" },
    Cmd { name: "daemon stop", group: "Other", usage: "threadline daemon stop", about: "Stop the background service", options: &[], result: "null", example: "threadline daemon stop" },
];

/// The command a line of words names: the longest name its first words match.
pub fn find(words: &[String]) -> Option<&'static Cmd> {
    let single = words.len() == 1;
    let words: Vec<&str> = words
        .iter()
        .enumerate()
        .map(|(i, w)| match (i, w.as_str()) {
            (0, "send") => "run",
            (0, "terminal") => "terminals",
            (0, "worktree") => "folder",
            (0, "answer") => "reply",
            (0, "hand-off") => "handoff",
            (0, "features") if single => "status",
            (_, other) => other,
        })
        .collect();
    COMMANDS.iter().filter(|c| c.name.split(' ').enumerate().all(|(i, w)| words.get(i) == Some(&w))).max_by_key(|c| c.name.len())
}

fn options_json(c: &Cmd) -> Value {
    Value::Array(c.options.iter().map(|o| json!({ "name": format!("--{}", o.name), "value": o.value, "about": o.about })).collect())
}

pub fn command_json(c: &Cmd) -> Value {
    json!({ "name": c.name, "group": c.group, "usage": c.usage, "about": c.about, "options": options_json(c), "result": c.result, "example": c.example })
}

pub fn all_json() -> Value {
    json!({
        "version": VERSION,
        "output": "With --json every command prints one line: {\"ok\": true, \"result\": …} or {\"ok\": false, \"error\": {\"code\", \"message\", \"fix\"}}.",
        "exit_codes": { "0": "ok", "1": "failed (or checks/journeys failed)", "2": "usage", "3": "ask: no answer yet", "124": "wait timed out; the work goes on" },
        "global_options": [
            { "name": "--json", "value": null, "about": "Machine-readable output" },
            { "name": "--repo", "value": "<path>", "about": "Repository (default: the one you're in)" },
            { "name": "--help", "value": null, "about": "Help for the command; never runs it" },
        ],
        "commands": COMMANDS.iter().map(command_json).collect::<Vec<_>>(),
        "errors": crate::fail::CODES.iter().map(|(code, about)| json!({ "code": code, "about": about })).collect::<Vec<_>>(),
    })
}

pub fn help_text() -> String {
    let mut out = String::from("threadline — drive Threadline from a terminal, a script or another agent\n\nUsage: threadline <command> [options]\n");
    let mut group = "";
    for c in COMMANDS {
        if c.group != group {
            group = c.group;
            out.push_str(&format!("\n{group}\n"));
        }
        let usage = c.usage.trim_start_matches("threadline ");
        if usage.chars().count() > 34 {
            out.push_str(&format!("  {usage}\n  {:<36}{}\n", "", c.about));
        } else {
            out.push_str(&format!("  {usage:<36}{}\n", c.about));
        }
    }
    out.push_str("\nEvery command\n  --json                              {\"ok\": true, \"result\": …} or {\"ok\": false, \"error\": {code, message, fix}}\n  --repo <path>                       Repository (default: the one you're in)\n  --help                              Help for one command (add --json for its reference)\n");
    out
}

pub fn command_text(c: &Cmd) -> String {
    let mut out = format!("{}\n\n{}\n", c.usage, c.about);
    if !c.options.is_empty() {
        out.push_str("\nOptions\n");
        for o in c.options {
            let flag = match o.value {
                Some(v) => format!("--{} {v}", o.name),
                None => format!("--{}", o.name),
            };
            out.push_str(&format!("  {flag:<34}{}\n", o.about));
        }
    }
    out.push_str(&format!("\nWith --json, result: {}\nExample: {}\n", c.result, c.example));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn finds_the_longest_matching_command() {
        assert_eq!(find(&words("feature new x")).map(|c| c.name), Some("feature new"));
        assert_eq!(find(&words("terminal send p hi")).map(|c| c.name), Some("terminals send"));
        assert_eq!(find(&words("terminal wait p")).map(|c| c.name), Some("terminals wait"));
        assert_eq!(find(&words("terminals split down")).map(|c| c.name), Some("terminals split"));
        assert_eq!(find(&words("features")).map(|c| c.name), Some("status"));
        assert_eq!(find(&words("features list")).map(|c| c.name), Some("features list"));
        assert_eq!(find(&words("map run --all")).map(|c| c.name), Some("map run"));
        assert!(find(&words("fly")).is_none());
    }

    #[test]
    fn the_reference_is_stable_json() {
        let all = all_json();
        assert_eq!(all["version"], VERSION);
        let names: Vec<&str> = all["commands"].as_array().expect("commands").iter().filter_map(|c| c["name"].as_str()).collect();
        for n in ["status", "feature new", "ship", "mcp", "guide", "wait"] {
            assert!(names.contains(&n), "{n} missing");
        }
        assert!(all["errors"].as_array().expect("errors").iter().any(|e| e["code"] == "usage"));
        assert!(help_text().contains("feature new"));
        assert!(command_text(find(&words("ship")).expect("ship")).contains("--merge"));
        assert_eq!(find(&words("browser click e3")).map(|c| c.name), Some("browser click"));
        assert_eq!(find(&words("browser tab new x")).map(|c| c.name), Some("browser tab"));
        assert_eq!(find(&words("device tap e3")).map(|c| c.name), Some("device tap"));
    }
}
