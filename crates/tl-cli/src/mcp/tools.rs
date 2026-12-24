use super::session::{feature_id, Session};
use crate::fail::Fail;
use crate::{parse, place, show};
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};
use tl_api::Request;
use tl_core::orchestration::{WorkState, WorkersView};
use tl_core::{FeatureId, FeatureView};

pub struct Reply {
    pub text: String,
    pub data: Value,
    pub image: Option<(String, String)>,
}

impl Reply {
    pub(super) fn new(text: impl Into<String>, data: Value) -> Self {
        Self { text: text.into(), data, image: None }
    }
}

type Run = fn(&mut Session, &Value) -> Result<Reply, Fail>;

pub struct Tool {
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    schema: fn() -> Value,
    read_only: bool,
    destructive: bool,
    run: Run,
}

const REPO_ABOUT: &str = "Repository path, or its name from list_repos. Defaults to the repository this client runs in.";
const ID_ABOUT: &str = "The feature, like \"FEAT-3\".";

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = match props {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    p.insert("repo".into(), json!({ "type": "string", "description": REPO_ABOUT }));
    json!({ "type": "object", "properties": p, "required": required, "additionalProperties": false })
}

fn with_id(more: Value, required: &[&str]) -> Value {
    let mut m = match more {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    m.insert("id".into(), json!({ "type": "string", "description": ID_ABOUT }));
    let mut req = vec!["id"];
    req.extend_from_slice(required);
    schema(Value::Object(m), &req)
}

const TARGET: &str = "An element: a ref from browser_snapshot like \"e3\", or a CSS selector.";
const PANE: &str = "A pane id from terminal_list or terminal_create.";
const CONFIRM: &str = "Must be true. Only set it after the person agreed to this.";

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "list_repos",
        title: "List repositories",
        description: "Lists the repositories open in Threadline (name, path, branch). Use it to find the `repo` to pass to other tools when the client doesn't run inside one.",
        schema: || json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        read_only: true,
        destructive: false,
        run: list_repos,
    },
    Tool {
        name: "all_work",
        title: "All work",
        description: "Every feature across Threadline's repositories (or one `repo`), grouped by state: needs_you, working, failed, waiting, done. Each row has id, title, step (Spec, Design, Build, Checks, Ship) and `next`, the action that moves it on. Start here to see what's going on.",
        schema: || json!({ "type": "object", "properties": { "repo": { "type": "string", "description": "Only this repository (path or name). Leave out for every repository." } }, "additionalProperties": false }),
        read_only: true,
        destructive: false,
        run: all_work,
    },
    Tool {
        name: "done_inbox",
        title: "Done inbox",
        description: "Builds, checks, pull requests and map runs that finished in the last two weeks, newest first, with whether each passed and its pull request link. Use it to report what finished while you were away.",
        schema: || json!({ "type": "object", "properties": { "repo": { "type": "string", "description": "Only this repository (path or name). Leave out for every repository." }, "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "At most this many (default 30)." } }, "additionalProperties": false }),
        read_only: true,
        destructive: false,
        run: done_inbox,
    },
    Tool {
        name: "create_feature",
        title: "Create a feature",
        description: "Starts a feature from one line or a short description. Threadline drafts a spec with acceptance criteria and open questions; read it with get_feature. Pass `message` to approve the spec and start the build right away (only when the person asked for that). Returns the new FEAT-n id.",
        schema: || {
            schema(
                json!({
                    "description": { "type": "string", "description": "What to build. The first line becomes the title." },
                    "from": { "type": "string", "description": "Branch to start from (default: the repository's default branch)." },
                    "only": { "type": "array", "items": { "type": "string" }, "description": "Check out only these folders (like apps/web) in the feature's folder, for a big monorepo." },
                    "repos": { "type": "array", "items": { "type": "string" }, "description": "Other repositories the feature changes too (names or paths), such as the web app that calls this API. Each gets its own folder, branch and pull request." },
                    "message": { "type": "string", "description": "Approve the spec and send this to the agent to start building." },
                    "agent": { "type": "string", "enum": ["claude", "codex"], "description": "Agent for the build (default: the repository's)." }
                }),
                &["description"],
            )
        },
        read_only: false,
        destructive: false,
        run: create_feature,
    },
    Tool {
        name: "get_feature",
        title: "Get a feature",
        description: "One feature in full: state, step, `next`, the spec (markdown) and whether it's approved, open spec questions with their ids and options, designs, checks, files changed, the agent's last reply, what it asked, its folder and branch, and the pull request.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: get_feature,
    },
    Tool {
        name: "edit_spec",
        title: "Edit the spec",
        description: "Replaces a feature's spec with new markdown. Read it first with get_feature and keep the parts you don't change. Only before the spec is approved.",
        schema: || with_id(json!({ "spec": { "type": "string", "description": "The whole spec as markdown." } }), &["spec"]),
        read_only: false,
        destructive: false,
        run: edit_spec,
    },
    Tool {
        name: "answer_spec_question",
        title: "Answer a spec question",
        description: "Answers one of the spec's open questions (ids from get_feature); the spec is updated with the answer. Pick one of its options or write your own. Ask the person when it's their call.",
        schema: || with_id(json!({ "question": { "type": "string", "description": "The question's id from get_feature." }, "answer": { "type": "string" } }), &["question", "answer"]),
        read_only: false,
        destructive: false,
        run: answer_question,
    },
    Tool {
        name: "approve_spec",
        title: "Approve the spec",
        description: "Approves the spec so designs and building can start. Do this once the questions are answered and the person is happy with it.",
        schema: || with_id(json!({}), &[]),
        read_only: false,
        destructive: false,
        run: approve_spec,
    },
    Tool {
        name: "draft_designs",
        title: "Draft designs",
        description: "Asks an agent for a few design options for the feature's screen. Takes minutes; wait_for the feature, then list them with get_feature (designs) and choose with pick_design.",
        schema: || with_id(json!({ "brief": { "type": "string", "description": "What the options should explore." }, "references": { "type": "array", "items": { "type": "string" }, "description": "Paths of reference images." }, "design_set": { "type": "string", "description": "The id of the design set to draw with, when the repository has several. Leave out to use the feature's." } }), &["brief"]),
        read_only: false,
        destructive: false,
        run: draft_designs,
    },
    Tool {
        name: "pick_design",
        title: "Pick a design",
        description: "Approves one design option (round and key from get_feature's designs) so the build follows it, or skips designing with skip: true.",
        schema: || with_id(json!({ "round": { "type": "integer", "minimum": 1 }, "key": { "type": "string", "description": "The option's key, like \"a\"." }, "skip": { "type": "boolean", "description": "Skip designs and build without one." } }), &[]),
        read_only: false,
        destructive: false,
        run: pick_design,
    },
    Tool {
        name: "send_message",
        title: "Start or continue the build",
        description: "Sends a message to the feature's agent: the first one starts the build in the feature's own folder and branch, later ones continue it (queued while it's busy). The spec must be approved. Returns at once; follow it with wait_for and read_thread.",
        schema: || with_id(json!({ "message": { "type": "string" }, "agent": { "type": "string", "enum": ["claude", "codex"], "description": "Which agent (default: the repository's, or the one already working)." } }), &["message"]),
        read_only: false,
        destructive: false,
        run: send_message,
    },
    Tool {
        name: "reply_to_agent",
        title: "Answer the agent",
        description: "Answers what a feature's agent asked (state needs_you, question in get_feature) so it carries on. Ask the person when the answer is theirs to give.",
        schema: || with_id(json!({ "answer": { "type": "string" } }), &["answer"]),
        read_only: false,
        destructive: false,
        run: reply_to_agent,
    },
    Tool {
        name: "mail_inbox",
        title: "Read a feature's messages",
        description: "Messages to and from a feature in its lead's mailbox: questions, progress reports, replies and notes between the lead, its workers (Claude Code or Codex) and the person. Marks what it got as read unless peek is true.",
        schema: || with_id(json!({ "peek": { "type": "boolean", "description": "Don't mark them read." } }), &[]),
        read_only: false,
        destructive: false,
        run: mail_inbox,
    },
    Tool {
        name: "mail_send",
        title: "Message the lead or a worker",
        description: "Posts in the lead's mailbox and wakes the recipient: into its running session, queued for its next turn, or a new turn when it's idle. kind is report (progress to the lead), reply (answers an ask; goes straight to an agent waiting on mail_ask) or send. id is the sender; leave it out when you write for the person.",
        schema: || {
            schema(
                json!({
                    "id": { "type": "string", "description": "The sending feature, like \"FEAT-4\"; leave out when writing for the person." },
                    "to": { "type": "string", "description": "The recipient: the lead or one of its workers." },
                    "kind": { "type": "string", "enum": ["send", "report", "reply"] },
                    "text": { "type": "string" }
                }),
                &["to", "text"],
            )
        },
        read_only: false,
        destructive: false,
        run: mail_send,
    },
    Tool {
        name: "mail_ask",
        title: "Ask the lead and wait",
        description: "A worker asks its lead (or `to`) a question and waits up to timeout_seconds (default 120, max 600) for the reply. answer is null when none came; it then arrives as the worker's next message.",
        schema: || with_id(json!({ "question": { "type": "string" }, "to": { "type": "string", "description": "Who to ask (default: the lead)." }, "timeout_seconds": { "type": "integer", "minimum": 0, "maximum": 600 } }), &["question"]),
        read_only: false,
        destructive: false,
        run: mail_ask,
    },
    Tool {
        name: "open_gate",
        title: "Stop for the person's decision",
        description: "Stops the feature's task for a decision only the person can make (\"Drop the old column?\" with options). It shows as a card in the app and a notification; the feature waits on you until it's decided. Waits up to timeout_seconds (default 120, max 600); choice is null when not decided yet, and then comes as the agent's next message.",
        schema: || with_id(json!({ "question": { "type": "string" }, "options": { "type": "array", "items": { "type": "string" }, "maxItems": 6 }, "timeout_seconds": { "type": "integer", "minimum": 0, "maximum": 600 } }), &["question"]),
        read_only: false,
        destructive: false,
        run: open_gate,
    },
    Tool {
        name: "stop",
        title: "Stop the agent",
        description: "Stops the feature's agent. The folder and changes stay. With workers: true also stops the workers it started.",
        schema: || with_id(json!({ "workers": { "type": "boolean" } }), &[]),
        read_only: false,
        destructive: false,
        run: stop,
    },
    Tool {
        name: "wait_for",
        title: "Wait for features",
        description: "Waits until the features settle (done, failed or stopped) or one asks a question, at most timeout_seconds (default 120, max 600). Returns each one's state and question. When it times out, call it again; the work goes on.",
        schema: || {
            schema(
                json!({
                    "ids": { "type": "array", "items": { "type": "string" }, "description": "Features to wait for, like [\"FEAT-3\"]." },
                    "until": { "type": "string", "enum": ["settled", "done", "working", "needs-you", "failed"], "description": "What to wait for (default settled)." },
                    "any": { "type": "boolean", "description": "Return when any one matches instead of all." },
                    "timeout_seconds": { "type": "integer", "minimum": 1, "maximum": 600 }
                }),
                &["ids"],
            )
        },
        read_only: true,
        destructive: false,
        run: wait_for,
    },
    Tool {
        name: "read_thread",
        title: "Read the thread",
        description: "The feature's history, oldest first: messages, the agent's replies and tool use, spec changes, checks and shipping. Use it to see what the agent did and said.",
        schema: || with_id(json!({ "limit": { "type": "integer", "minimum": 1, "maximum": 500, "description": "The last this many entries (default 40)." } }), &[]),
        read_only: true,
        destructive: false,
        run: read_thread,
    },
    Tool {
        name: "get_changes",
        title: "Get changes",
        description: "The files the feature changed with lines added and removed, plus its folder, branch and base commit.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: get_changes,
    },
    Tool {
        name: "get_diff",
        title: "Get the diff",
        description: "The feature's changes as a unified diff, new files included; one file with `path`. Long diffs are cut at max_chars (default 60000); ask per path then.",
        schema: || with_id(json!({ "path": { "type": "string", "description": "One file, relative to the repository." }, "max_chars": { "type": "integer", "minimum": 1000 } }), &[]),
        read_only: true,
        destructive: false,
        run: get_diff,
    },
    Tool {
        name: "run_checks",
        title: "Run checks",
        description: "Runs the repository's checks (tests, lint) in the feature's folder and waits up to wait_seconds (default 300, 0 to return at once). Returns passed or failed with the end of the output.",
        schema: || with_id(json!({ "command": { "type": "string", "description": "Run this instead of the repository's checks command." }, "wait_seconds": { "type": "integer", "minimum": 0, "maximum": 600 } }), &[]),
        read_only: false,
        destructive: false,
        run: run_checks,
    },
    Tool {
        name: "run_map",
        title: "Run the map",
        description: "Runs the feature map's journeys: one `screen`, or every screen with all: true (only: failing or out_of_date for some). Threadline first gets this Mac ready (starts the app's services); when something needs the person, it says so. Returns at once; read map_results or get_ready_status after.",
        schema: || {
            schema(
                json!({
                    "screen": { "type": "string", "description": "A screen id from map_results." },
                    "all": { "type": "boolean" },
                    "only": { "type": "string", "enum": ["failing", "out_of_date"] }
                }),
                &[],
            )
        },
        read_only: false,
        destructive: false,
        run: run_map,
    },
    Tool {
        name: "map_results",
        title: "Map results",
        description: "Without `screen`: every map screen with its health and latest run (passed, steps). With `screen`: its recent runs step by step, with failure details and screenshot names to open with get_screenshot.",
        schema: || schema(json!({ "screen": { "type": "string" }, "runs": { "type": "integer", "minimum": 1, "maximum": 20, "description": "With screen: this many recent runs (default 3)." } }), &[]),
        read_only: true,
        destructive: false,
        run: map_results,
    },
    Tool {
        name: "get_context",
        title: "Get context",
        description: "One compact briefing before working somewhere: the rules that apply (most specific first, from AGENTS.md, CLAUDE.md, skills and the docs they point to), linked docs with one-line summaries and paths, recent changes, decision records for the area, work threads collected outside Threadline, open work and known failing checks. `query` is an area name, a path, an issue key (ABC-123, FEAT-3, #45) or words; leave it out for the whole repository. `budget` cuts it to about that many tokens (default 1200).",
        schema: || schema(json!({ "query": { "type": "string" }, "budget": { "type": "integer", "minimum": 200, "maximum": 20000 } }), &[]),
        read_only: true,
        destructive: false,
        run: get_context,
    },
    Tool {
        name: "confluence_status",
        title: "Confluence status",
        description: "Whether Confluence is connected and to which site, the spaces and pages this repository reads as docs (path, page id, title, version, last editor, labels), when they were last read, and anything that needs the person (a revoked token, a page that is gone, a rate limit).",
        schema: || schema(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: confluence_status,
    },
    Tool {
        name: "confluence_search",
        title: "Search Confluence",
        description: "Spaces this account sees and pages matching `query`: plain words (title or text), or CQL such as `space = ENG and label = runbook`. Returns ids, titles, spaces and links. Read-only.",
        schema: || schema(json!({ "query": { "type": "string" } }), &[]),
        read_only: true,
        destructive: false,
        run: confluence_search,
    },
    Tool {
        name: "confluence_read",
        title: "Read a Confluence page",
        description: "A Confluence page as Markdown with its title, link and version. `target` is the path of a doc read from Confluence (threadline/confluence/…), a page id, a title of a page read here, or a Confluence link. A page already read as a doc is answered from the copy kept here. Read-only.",
        schema: || schema(json!({ "target": { "type": "string" } }), &["target"]),
        read_only: true,
        destructive: false,
        run: confluence_read,
    },
    Tool {
        name: "confluence_publish",
        title: "Publish a doc to Confluence",
        description: "Publishes a repository doc (`path`) to Confluence: as a new page under `parent`, or as the next version of `page` (each a page read here, by doc path, id, link or title). Without `confirm: true` it only returns the plan. A page that moved on in Confluence since it was read is not written over: sync first.",
        schema: || schema(json!({ "path": { "type": "string" }, "parent": { "type": "string" }, "page": { "type": "string" }, "title": { "type": "string" }, "confirm": { "type": "boolean", "description": "Must be true to write to Confluence. Leave it out to see the plan." } }), &["path"]),
        read_only: false,
        destructive: false,
        run: confluence_publish,
    },
    Tool {
        name: "confluence_comment",
        title: "Comment on a Confluence page",
        description: "Without `text`, lists the comments on a page read from Confluence (`target`): those below it and those on a piece of its text, with replies and whether each is resolved. With `text` and `confirm: true`, adds a comment below the page, or a reply when `reply_to` is a comment id. With `resolve` (a comment id on a piece of text) and `confirm: true`, resolves it.",
        schema: || schema(json!({ "target": { "type": "string" }, "text": { "type": "string" }, "reply_to": { "type": "string" }, "resolve": { "type": "string" }, "confirm": { "type": "boolean", "description": "Must be true to write to Confluence." } }), &["target"]),
        read_only: false,
        destructive: false,
        run: confluence_comment,
    },
    Tool {
        name: "notion_status",
        title: "Notion status",
        description: "Whether Notion is connected and to which workspace, the pages this repository reads as docs (with each copy's state: current, changed here, changed in Notion, gone), where each kind of doc is published and whether that kind is switched on, and anything that needs the person (a revoked token, a page that is no longer shared).",
        schema: || schema(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: notion_status,
    },
    Tool {
        name: "notion_search",
        title: "Search Notion",
        description: "Pages and databases shared with the Notion integration whose title matches `query` (empty lists the most recently edited). Returns id, kind, title and link. Only what the person shared with the integration is visible.",
        schema: || schema(json!({ "query": { "type": "string" } }), &[]),
        read_only: true,
        destructive: false,
        run: notion_search,
    },
    Tool {
        name: "notion_read",
        title: "Read a Notion page",
        description: "A Notion page as Markdown, with its title, link and properties as front matter. `target` is the path of a doc read from Notion (threadline/notion/…), a page id or a Notion link. A page already read as a doc is answered from the copy kept here.",
        schema: || schema(json!({ "target": { "type": "string" } }), &["target"]),
        read_only: true,
        destructive: false,
        run: notion_read,
    },
    Tool {
        name: "notion_publish",
        title: "Publish docs to Notion",
        description: "Publishes docs to Notion. Without `confirm: true` it only returns the plan (a dry run): each doc with create, update, unchanged or skip, its block count and destination. With `confirm: true` it publishes that plan and waits. Only kinds the person switched on in Settings → Notion go out; pages Threadline created are edited in place and no other page is touched. `paths` limits it to those docs. Ask the person before confirming.",
        schema: || schema(json!({ "paths": { "type": "array", "items": { "type": "string" } }, "confirm": { "type": "boolean", "description": "Must be true to write to Notion. Leave it out to see the plan." } }), &[]),
        read_only: false,
        destructive: false,
        run: notion_publish,
    },
    Tool {
        name: "linear_issues",
        title: "List Linear issues",
        description: "Issues of the Linear teams this repository shows, from what Threadline keeps on this Mac: key, status, priority, assignee, title, link and suggested branch. Open issues unless `closed` is true. `mine` keeps yours; `state` a status by name; `assignee` a person (`me`, `none`, a name or email); `query` words in the title or key. Read-only.",
        schema: || schema(json!({ "mine": { "type": "boolean" }, "closed": { "type": "boolean" }, "state": { "type": "string" }, "assignee": { "type": "string" }, "query": { "type": "string" } }), &[]),
        read_only: true,
        destructive: false,
        run: linear_issues,
    },
    Tool {
        name: "linear_issue",
        title: "Read a Linear issue",
        description: "One Linear issue as Markdown: status, priority, assignee, labels, cycle, project, description, sub-issues, relations, links and comments. `key` is like ABC-123; without it, the issue of the feature you are in or the one your branch names. Read-only.",
        schema: || schema(json!({ "key": { "type": "string" } }), &[]),
        read_only: true,
        destructive: false,
        run: linear_issue,
    },
    Tool {
        name: "linear_create",
        title: "Create a Linear issue",
        description: "Creates an issue in Linear, visible to the whole team. Without `confirm: true` it only says what would be created. `title` is needed; `team` is the team key when the repository shows several; `state`, `assignee` (`me`, a name or email) and `labels` are given by name, `priority` as none, urgent, high, medium or low, `parent` as an issue key. Ask the person before confirming.",
        schema: || schema(json!({ "title": { "type": "string" }, "description": { "type": "string", "description": "Markdown" }, "team": { "type": "string" }, "state": { "type": "string" }, "priority": { "type": "string" }, "assignee": { "type": "string" }, "labels": { "type": "array", "items": { "type": "string" } }, "parent": { "type": "string" }, "confirm": { "type": "boolean", "description": "Must be true to write to Linear. Leave it out to see what would be created." } }), &["title"]),
        read_only: false,
        destructive: false,
        run: linear_create,
    },
    Tool {
        name: "linear_update",
        title: "Change a Linear issue",
        description: "Changes an issue in Linear, visible to the whole team: `title`, `description` (replaces it), `state`, `priority`, `assignee` (`me`, `none`, a name or email) and `labels` (replaces them), each by name. Without `confirm: true` it only lists what would change, as `status: Todo → In Review`. `key` is like ABC-123; without it, the issue of your feature or branch. Ask the person before confirming.",
        schema: || schema(json!({ "key": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "state": { "type": "string" }, "priority": { "type": "string" }, "assignee": { "type": "string" }, "labels": { "type": "array", "items": { "type": "string" } }, "confirm": { "type": "boolean", "description": "Must be true to write to Linear. Leave it out to see what would change." } }), &[]),
        read_only: false,
        destructive: false,
        run: linear_update,
    },
    Tool {
        name: "linear_comment",
        title: "Comment on a Linear issue",
        description: "Posts a comment on a Linear issue as the person, visible to the whole team. Without `confirm: true` it only shows the comment. `body` is Markdown. `key` is like ABC-123; without it, the issue of your feature or branch. Ask the person before confirming.",
        schema: || schema(json!({ "key": { "type": "string" }, "body": { "type": "string" }, "confirm": { "type": "boolean", "description": "Must be true to post. Leave it out to see the comment first." } }), &["body"]),
        read_only: false,
        destructive: false,
        run: linear_comment,
    },
    Tool {
        name: "ask_docs",
        title: "Ask the docs",
        description: "Answers a question about the repository from its docs, generated reference, wiki, rules, decisions and code. Passages are found by full-text search on this Mac; Threadline's agent answers from them only and cites each as [n] with file and line, or says it is not found rather than guessing. `passages_only` skips the agent and returns the ranked passages, which is faster when you can read them yourself.",
        schema: || schema(json!({ "question": { "type": "string" }, "passages_only": { "type": "boolean", "description": "Return the ranked passages without an agent's answer" } }), &["question"]),
        read_only: true,
        destructive: false,
        run: ask_docs,
    },
    Tool {
        name: "release_notes",
        title: "Draft release notes",
        description: "Drafts release notes from what shipped since the last tag (or `since`): shipped features, collected work that landed and other commits, grouped as Added, Changed and Fixed in the style the repository's CHANGELOG.md already uses. `write` puts them under Unreleased in CHANGELOG.md; without it nothing is written, so a person can review the draft first.",
        schema: || schema(json!({ "since": { "type": "string", "description": "A tag or commit to start after; the newest tag when left out" }, "write": { "type": "boolean" } }), &[]),
        read_only: false,
        destructive: false,
        run: release_notes,
    },
    Tool {
        name: "docs_check",
        title: "Check the docs",
        description: "Checks the repository's docs: paragraphs pinned to code that changed since they were written (with the pin id), broken links and heading anchors, references to files and symbols that no longer exist, and the team's style rules (terms, banned words, heading case). `feature` limits it to what that feature's change touches. Each finding has doc, line, rule, level and message.",
        schema: || schema(json!({ "feature": { "type": "string", "description": "A feature id such as FEAT-3" } }), &[]),
        read_only: true,
        destructive: false,
        run: docs_check,
    },
    Tool {
        name: "list_rules",
        title: "List rules",
        description: "The repository's agent rule files by layer (global, team, personal): instruction files, skills, subagents, commands and the docs they point to, each with its key rules and the areas it applies to.",
        schema: || schema(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: list_rules,
    },
    Tool {
        name: "list_agent_tools",
        title: "List agents' MCP servers and skills",
        description: "Every MCP server in the settings of the agents on this Mac (Claude Code, Codex, Cursor and others) with the agents that have each, plus the skills installed for Claude Code and Codex. Read-only; secret values are never included.",
        schema: || schema(json!({ "kind": { "type": "string", "enum": ["all", "servers", "skills"], "description": "What to list (default all)." } }), &[]),
        read_only: true,
        destructive: false,
        run: list_agent_tools,
    },
    Tool {
        name: "tidy_suggestions",
        title: "Tidy suggestions",
        description: "Clean-ups of the feature map and docs index the agent proposed and nobody has decided yet: each with its id, group (map or docs), change, reason, and before → after. Whether a look is running.",
        schema: || schema(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: tidy_suggestions,
    },
    Tool {
        name: "tidy",
        title: "Tidy the map and docs",
        description: "look: true asks the repository's agent (read-only) for clean-ups of the map and docs index; they wait for review and change nothing. accept: ids (or [\"all\"]) applies proposals from tidy_suggestions and commits threadline/map.json and threadline/docs.json; reject: ids turns them down for good. accept and reject need confirm: true; only after the person agreed.",
        schema: || {
            schema(
                json!({
                    "look": { "type": "boolean" },
                    "accept": { "type": "array", "items": { "type": "string" } },
                    "reject": { "type": "array", "items": { "type": "string" } },
                    "confirm": { "type": "boolean", "description": CONFIRM }
                }),
                &[],
            )
        },
        read_only: false,
        destructive: false,
        run: tidy,
    },
    Tool {
        name: "list_domains",
        title: "Backend domains",
        description: "A backend repository's domain map, read from its code without running it: areas of domains, each with its folders and how many endpoints, tables, jobs, docs and recent commits it has. Pass `find` to search instead: domains by name, endpoints by path (`GET /orders/{id}` narrows to a method) and tables by name. Empty for a repository with no endpoints or tables.",
        schema: || schema(json!({ "find": { "type": "string", "description": "A domain name, a path or part of one, or a table name." } }), &[]),
        read_only: true,
        destructive: false,
        run: list_domains,
    },
    Tool {
        name: "get_domain",
        title: "One backend domain",
        description: "One domain from list_domains by id: its endpoints (method, full path, handler file and line, guards, request and response models; 100 a page), tables with relations, jobs, outside calls, docs, recent commits and tests. Narrow endpoints with `find` and `method`, page with `offset`.",
        schema: || {
            schema(
                json!({
                    "domain": { "type": "string", "description": "The domain's id from list_domains." },
                    "find": { "type": "string", "description": "Only endpoints whose path, handler or file has this text." },
                    "method": { "type": "string", "description": "Only this HTTP method." },
                    "offset": { "type": "integer", "minimum": 0 }
                }),
                &["domain"],
            )
        },
        read_only: true,
        destructive: false,
        run: get_domain,
    },
    Tool {
        name: "find_endpoint",
        title: "Find an endpoint by path",
        description: "The endpoint that answers a path: its domain, handler file and line, guards, request and response models with where they are defined, and docs that mention it. Path parameters match whatever they are called. When several endpoints fit, lists them.",
        schema: || schema(json!({ "path": { "type": "string", "description": "A full path like /orders/{id}, or part of one." }, "method": { "type": "string", "description": "GET, POST, … when several methods share the path." } }), &["path"]),
        read_only: true,
        destructive: false,
        run: find_endpoint,
    },
    Tool {
        name: "endpoint_impact",
        title: "What a change reaches in connected repositories",
        description: "For a change to a backend: the endpoints it removes, moves or changes (request, response or guard), each with the screens and modules of the connected client repositories that call it today (repo, screen, file and line). For a change to a client app: new calls that no connected backend answers. `broken` also lists calls that already reach no endpoint. Looks at the working folder against the default branch unless `ref` (a branch, a commit or base..head), `id` (a feature) or `thread` (a collected thread) is given. Repositories are connected as a project in Repository setup; `checked` names the ones looked at.",
        schema: || schema(json!({ "ref": { "type": "string", "description": "A branch, a commit, or base..head." }, "id": { "type": "string", "description": "A feature id like FEAT-3." }, "thread": { "type": "string", "description": "A collected thread id from work_threads." } }), &[]),
        read_only: true,
        destructive: false,
        run: endpoint_impact,
    },
    Tool {
        name: "work_threads",
        title: "Work collected outside Threadline",
        description: "Threads of work done outside Threadline (Claude Code and Codex sessions in other terminals, commits, pull requests), grouped by issue key, else branch, else pull request. Pass `find` (an issue key like ENG-482, a pull request number like #32 or its address, or text) to narrow it. Each thread has id, title, issue_key, state (waiting, working, in_review, local, merged, quiet), its sessions, pull requests, commit count and the folders it changed. Empty until collecting is turned on for the repository in Settings.",
        schema: || schema(json!({ "find": { "type": "string", "description": "An issue key, a pull request number or address, or text in a title or branch." } }), &[]),
        read_only: true,
        destructive: false,
        run: work_threads,
    },
    Tool {
        name: "list_ports",
        title: "Listening ports",
        description: "Listening TCP ports of the servers features run on this machine (started from a feature's terminals, preview, commands, agent runs or journey runs), one row each: port, url, command, pid, started_by, uptime_s, with repo and feature. `conflicts` lists ports two features want at once. Use it to find the address of a feature's dev server, or to see why a port is taken. Every repository unless `repo`; one feature with `id`.",
        schema: || json!({ "type": "object", "properties": { "repo": { "type": "string", "description": "Only this repository (path or name). Leave out for every repository." }, "id": { "type": "string", "description": "Only this feature, like \"FEAT-3\"; needs the repository it is in." } }, "additionalProperties": false }),
        read_only: true,
        destructive: false,
        run: list_ports,
    },
    Tool {
        name: "find_by_link",
        title: "Find work by a link",
        description: "The features and collected threads tied to a pull request or issue address, an issue key such as ABC-123, or a number such as #12: a feature started from that issue, one whose pull request it is, or one it was attached to. `can_start` says a feature can be started from it with start_from_link.",
        schema: || schema(json!({ "link": { "type": "string", "description": "A pull request or issue address, an issue key, or #number." } }), &["link"]),
        read_only: true,
        destructive: false,
        run: find_by_link,
    },
    Tool {
        name: "start_from_link",
        title: "Start a feature from a link",
        description: "Starts a feature from a pull request address (its folder starts on top of the pull request's branch; its title, text, unresolved review comments and failing checks become the spec) or from an issue address or key (the issue becomes the spec and the feature's pull request closes it). When a feature is already tied to the link it is returned instead, unless new is true.",
        schema: || schema(json!({ "link": { "type": "string", "description": "A pull request or issue address, or an issue key." }, "new": { "type": "boolean", "description": "Start another feature even when one is already tied to it." } }), &["link"]),
        read_only: false,
        destructive: false,
        run: start_from_link,
    },
    Tool {
        name: "references",
        title: "A feature's links",
        description: "Addresses attached to a feature: pull requests, issues and any other page, each with its kind, key and title.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: references,
    },
    Tool {
        name: "add_reference",
        title: "Attach a link to a feature",
        description: "Attaches an address (https://…) to a feature so it can be found by it later; title is what to call it.",
        schema: || with_id(json!({ "url": { "type": "string" }, "title": { "type": "string" } }), &["url"]),
        read_only: false,
        destructive: false,
        run: add_reference,
    },
    Tool {
        name: "remove_reference",
        title: "Detach a link from a feature",
        description: "Takes an attached address off a feature, so the feature is no longer found by it. The feature's own issue and pull request stay.",
        schema: || with_id(json!({ "url": { "type": "string" } }), &["url"]),
        read_only: false,
        destructive: false,
        run: remove_reference,
    },
    Tool {
        name: "search_sessions",
        title: "Search every agent session",
        description: "Full-text search over what was asked, what agents said and their tool calls in every Claude Code and Codex session of a repository and its worktrees, wherever the session was started (Threadline, a terminal, an editor, sessions collected from outside). Finds words, \"quoted phrases\", file names, issue keys and addresses such as a pull request link. Results are grouped by session, newest first, with up to three matching messages each (`#n` is the message's place in the session); `feature` names the Threadline feature the session belongs to, `thread` a collected thread. `next` is the cursor for the following page. While `indexing` is set, session files are still being read: call again for the rest.",
        schema: || {
            schema(
                json!({
                    "query": { "type": "string", "description": "Words that must all appear in one message; put a phrase in double quotes." },
                    "all_repos": { "type": "boolean", "description": "Search every repository opened lately instead of one." },
                    "agent": { "type": "string", "description": "Only this agent: claude or codex." },
                    "role": { "type": "string", "enum": ["user", "agent", "tool"], "description": "Only what the person asked, what the agent said, or tool calls." },
                    "since": { "type": "string", "description": "Only messages after this: 7d, 12h, 2w or a day like 2026-12-01." },
                    "until": { "type": "string", "description": "Only messages before this, in the same form." },
                    "cursor": { "type": "string", "description": "`next` from the page before." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Sessions per page (20 by default)." }
                }),
                &["query"],
            )
        },
        read_only: true,
        destructive: false,
        run: search_sessions,
    },
    Tool {
        name: "work_thread",
        title: "One collected thread",
        description: "One thread from work_threads by id (`issue:ENG-482`, `branch:feat/x`), issue key or pull request number: what was asked in each session (full prompts), its commits with files, pull requests with state, changed folders and a timeline.",
        schema: || schema(json!({ "thread": { "type": "string", "description": "The thread's id, its issue key, or a pull request number like #32." } }), &["thread"]),
        read_only: true,
        destructive: false,
        run: work_thread,
    },
    Tool {
        name: "work_report",
        title: "Report of done, in progress and next",
        description: "A report written from the repository's Threadline features and the work collected outside Threadline, with nothing listed twice: Done, In progress and Next by issue key, feature or thread, each with what changed in a sentence or two, its pull requests with number and state, and counts of merged pull requests, commits, files and the folders touched. Next comes from open threads, unmerged pull requests, failing CI and features waiting on the person. `period` is this_week (the default), last_week or since_last; `from` and `to` (yyyy-mm-dd) give a range of your own; `all: true` covers every repository. The text is Markdown ready to paste; nothing is sent anywhere.",
        schema: || {
            schema(
                json!({
                    "period": { "type": "string", "enum": ["this_week", "last_week", "since_last"] },
                    "from": { "type": "string", "description": "First day, yyyy-mm-dd, in local time." },
                    "to": { "type": "string", "description": "Last day, yyyy-mm-dd; today when left out." },
                    "all": { "type": "boolean", "description": "Every repository in the sidebar instead of one." }
                }),
                &[],
            )
        },
        read_only: true,
        destructive: false,
        run: work_report,
    },
    Tool {
        name: "pr_checks",
        title: "Remote CI of a pull request",
        description: "The checks on a pull request's latest commit, and when one failed: the failing step, the names of the failed tests and the last lines of the failing job's log, cut down to what matters. Pass `pr` (a number like 214, its address, or its branch); without it you get your open pull requests in the repository with their state (running, failed with the failing jobs, passed, ready to merge with the review state). Fix a failure from this log and push; don't rerun the whole suite locally.",
        schema: || schema(json!({ "pr": { "type": "string", "description": "The pull request: its number, `#214`, its address or its branch." } }), &[]),
        read_only: true,
        destructive: false,
        run: pr_checks,
    },
    Tool {
        name: "get_screenshot",
        title: "Get a screenshot",
        description: "A screenshot (or other file) from a map run, by run id and file name from map_results. Images come back as images.",
        schema: || schema(json!({ "run": { "type": "string" }, "name": { "type": "string" } }), &["run", "name"]),
        read_only: true,
        destructive: false,
        run: get_screenshot,
    },
    Tool {
        name: "get_ready_status",
        title: "Get-ready status",
        description: "What the map runs are waiting for on this Mac: each item (services, installs, sign-ins) and whether it's ready, plus the run queue and Run all progress. Use it after run_map says it's getting ready.",
        schema: || schema(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: get_ready_status,
    },
    Tool {
        name: "ship",
        title: "Ship",
        description: "Opens a pull request for the feature (method pull_request, the default; draft: true for a draft) or merges it into its base branch (method merge). Pushes the branch. Needs confirm: true; only after the person agreed.",
        schema: || with_id(json!({ "method": { "type": "string", "enum": ["pull_request", "merge"] }, "draft": { "type": "boolean" }, "confirm": { "type": "boolean", "description": CONFIRM } }), &["confirm"]),
        read_only: false,
        destructive: true,
        run: ship,
    },
    Tool {
        name: "merge_pr",
        title: "Merge the pull request",
        description: "Merges the feature's open pull request on GitHub (style squash, merge or rebase; auto: true merges once its checks pass). Needs confirm: true; only after the person agreed.",
        schema: || with_id(json!({ "style": { "type": "string", "enum": ["squash", "merge", "rebase"] }, "auto": { "type": "boolean" }, "confirm": { "type": "boolean", "description": CONFIRM } }), &["confirm"]),
        read_only: false,
        destructive: true,
        run: merge_pr,
    },
    Tool {
        name: "best_of_n",
        title: "Try several ways",
        description: "Runs the same task on 2 to 4 attempts at once, each a worker feature with its own folder and branch, optionally with different agents and models. The task defaults to the feature's spec, which must be approved. Follow with wait_for on the attempt ids, then get_attempts, compare_attempts and pick_attempt.",
        schema: || {
            with_id(
                json!({
                    "attempts": { "type": "array", "minItems": 2, "maxItems": 4, "items": { "type": "object", "properties": { "agent": { "type": "string", "enum": ["claude", "codex"] }, "model": { "type": "string" } }, "additionalProperties": false }, "description": "One entry per attempt (default: claude and codex)." },
                    "task": { "type": "string", "description": "What every attempt does (default: the spec)." }
                }),
                &[],
            )
        },
        read_only: false,
        destructive: false,
        run: best_of_n,
    },
    Tool {
        name: "get_attempts",
        title: "Get attempts",
        description: "A feature's attempt groups, newest first: each attempt's agent, model, state, files and lines changed, checks and last reply, the comparing agent's recommendation with reasons, and which attempt was kept.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: get_attempts,
    },
    Tool {
        name: "compare_attempts",
        title: "Compare attempts",
        description: "Once every attempt has settled, a read-only agent reads their diffs and checks and recommends one with reasons. Returns at once; get_attempts shows the recommendation when it's done.",
        schema: || with_id(json!({ "agent": { "type": "string", "enum": ["claude", "codex"] } }), &[]),
        read_only: false,
        destructive: false,
        run: compare_attempts,
    },
    Tool {
        name: "pick_attempt",
        title: "Pick an attempt",
        description: "Keeps one attempt: its changes go into the feature's own folder and branch, and the other attempts' folders are removed (their branches and threads stay). keep lists attempts whose folders stay; drop_all: true keeps none of them. Needs confirm: true; only after the person agreed.",
        schema: || {
            with_id(
                json!({
                    "winner": { "type": "string", "description": "The attempt to keep, like \"FEAT-5\"." },
                    "keep": { "type": "array", "items": { "type": "string" } },
                    "drop_all": { "type": "boolean" },
                    "confirm": { "type": "boolean", "description": CONFIRM }
                }),
                &["confirm"],
            )
        },
        read_only: false,
        destructive: true,
        run: pick_attempt,
    },
    Tool {
        name: "hand_off",
        title: "Hand off to another agent",
        description: "Hands the feature to another agent, or a fresh session of the same one, in the same folder, starting from a written note (goal, spec, what's done, what's left, open questions, last errors). Without note it returns the drafted note and changes nothing; pass note (edited or as drafted) to hand off. A running agent is stopped first unless keep_running: true, which waits for its turn to end. Use it when an agent hits its plan limit.",
        schema: || {
            with_id(
                json!({
                    "agent": { "type": "string", "enum": ["claude", "codex"], "description": "Who takes over (default: a fresh session of the same agent)." },
                    "note": { "type": "string" },
                    "keep_running": { "type": "boolean" }
                }),
                &[],
            )
        },
        read_only: false,
        destructive: false,
        run: hand_off,
    },
    Tool {
        name: "browser_open",
        title: "Open the browser",
        description: "Starts the feature's headless browser (the person watches it live in the feature's Browser pane) and opens `url`, or the feature's preview when you leave it out; a preview that's set up but stopped is started first. Then call browser_snapshot to see the page.",
        schema: || with_id(json!({ "url": { "type": "string", "description": "Address to open; localhost:3000 works. Default: the preview." } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "open"),
    },
    Tool {
        name: "browser_navigate",
        title: "Navigate",
        description: "Goes to `url` in the current tab (action goto), or back, forward or reload. Answers with the page title and address, and any new console errors.",
        schema: || with_id(json!({ "action": { "type": "string", "enum": ["goto", "back", "forward", "reload"] }, "url": { "type": "string" } }), &[]),
        read_only: false,
        destructive: false,
        run: super::browser::navigate,
    },
    Tool {
        name: "browser_snapshot",
        title: "Snapshot the page",
        description: "The page as an accessibility tree, one line per element: role, name, state and a ref like [ref=e3] on every control. Act on elements by ref with browser_click, browser_fill and the rest. Refs stay the same while the element is on the page. `interactive` keeps only controls and headings, for long pages.",
        schema: || with_id(json!({ "interactive": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "snapshot"),
    },
    Tool {
        name: "browser_click",
        title: "Click",
        description: "Clicks an element by ref from browser_snapshot (e3) or by CSS selector, then waits for the page to settle. Answers with the page and new console errors.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "click"),
    },
    Tool {
        name: "browser_hover",
        title: "Hover",
        description: "Moves the mouse over an element, for menus and tooltips.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "hover"),
    },
    Tool {
        name: "browser_fill",
        title: "Fill a field",
        description: "Clears a text field and types `value`, like a person would (frameworks see input events). On a select box it picks the option.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "value": { "type": "string" } }), &["target", "value"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "fill"),
    },
    Tool {
        name: "browser_type",
        title: "Type",
        description: "Types `text` into `target` (or wherever the focus is) without clearing it.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "text": { "type": "string" } }), &["text"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "type"),
    },
    Tool {
        name: "browser_select",
        title: "Select an option",
        description: "Picks an option of a select box by its label or value.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "value": { "type": "string" } }), &["target", "value"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "select"),
    },
    Tool {
        name: "browser_press",
        title: "Press a key",
        description: "Presses a key or chord: Enter, Tab, Escape, Backspace, ArrowDown, Meta+a. With `target`, focuses it first.",
        schema: || with_id(json!({ "key": { "type": "string" }, "target": { "type": "string", "description": TARGET } }), &["key"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "press"),
    },
    Tool {
        name: "browser_scroll",
        title: "Scroll",
        description: "Scrolls the page by `dy` pixels (negative is up; default 600 down), or brings `target` into view. Answers where the page is now.",
        schema: || with_id(json!({ "dy": { "type": "integer" }, "target": { "type": "string", "description": TARGET } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "scroll"),
    },
    Tool {
        name: "browser_screenshot",
        title: "Screenshot",
        description: "Saves a PNG of the page to `path` (or Threadline's data folder) and answers with where. `full` takes the whole page; `inline` also returns the image.",
        schema: || with_id(json!({ "path": { "type": "string", "description": "Absolute path for the PNG." }, "full": { "type": "boolean" }, "inline": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: super::browser::screenshot,
    },
    Tool {
        name: "browser_console",
        title: "Console messages",
        description: "What the current tab logged (errors, warnings, logs, uncaught exceptions), newest last, at most 50. `errors` for errors only; `clear` empties it after reading.",
        schema: || with_id(json!({ "errors": { "type": "boolean" }, "clear": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "console"),
    },
    Tool {
        name: "browser_network",
        title: "Network errors",
        description: "Requests from the current tab that failed or answered 4xx/5xx: method, status or error, address.",
        schema: || with_id(json!({ "clear": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "network"),
    },
    Tool {
        name: "browser_wait",
        title: "Wait for the page",
        description: "Waits until `text` shows, `gone` text goes, an element matching `selector` is visible, the address contains `url`, or (`navigation`) the next page load. Fails after `timeout_seconds` (default 10, at most 60).",
        schema: || with_id(json!({ "text": { "type": "string" }, "gone": { "type": "string" }, "selector": { "type": "string" }, "url": { "type": "string" }, "navigation": { "type": "boolean" }, "timeout_seconds": { "type": "number" } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "wait"),
    },
    Tool {
        name: "browser_tabs",
        title: "Tabs",
        description: "Lists the browser's tabs (action list), opens one (new, with `url`), switches (switch, with `index` from the list) or closes one (close; default the current).",
        schema: || with_id(json!({ "action": { "type": "string", "enum": ["list", "new", "switch", "close"] }, "index": { "type": "integer", "minimum": 1 }, "url": { "type": "string" } }), &[]),
        read_only: false,
        destructive: false,
        run: super::browser::tabs,
    },
    Tool {
        name: "browser_eval",
        title: "Run JavaScript",
        description: "Runs a JavaScript expression in the page and answers with its value (as JSON, at most 4000 characters). Only on the app under development (localhost or the preview's address), never on other sites. Prefer snapshot and the actions; use this to read state they can't show.",
        schema: || with_id(json!({ "expression": { "type": "string" } }), &["expression"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "eval"),
    },
    Tool {
        name: "browser_notes",
        title: "Read notes on the app",
        description: "The notes the person pinned to elements of the running app (Annotate in the Preview or Browser pane) and hasn't sent yet. Each has its number, what they wrote, the page, the element's CSS selector and words, its box, the source file and component when the page says, and a picture of the element. Pass `resolve` with note numbers to mark them done once you've made the change; `all` also lists sent and resolved notes.",
        schema: || with_id(json!({ "all": { "type": "boolean" }, "resolve": { "type": "array", "items": { "type": "integer", "minimum": 1 }, "description": "Note numbers to mark done." } }), &[]),
        read_only: false,
        destructive: false,
        run: super::browser::notes,
    },
    Tool {
        name: "browser_close",
        title: "Close the browser",
        description: "Closes the feature's browser and its tabs.",
        schema: || with_id(json!({}), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "close"),
    },
    Tool {
        name: "browser_dblclick",
        title: "Double-click",
        description: "Double-clicks an element by ref or CSS selector.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "dblclick"),
    },
    Tool {
        name: "browser_check",
        title: "Check or uncheck",
        description: "Ticks (`checked` true, the default) or unticks a checkbox, radio or switch; does nothing when it already is, and fails when the click didn't change it.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "checked": { "type": "boolean" } }), &["target"]),
        read_only: false,
        destructive: false,
        run: super::browser::check,
    },
    Tool {
        name: "browser_focus",
        title: "Focus",
        description: "Puts the keyboard focus on an element, for keys sent with browser_press afterwards.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "focus"),
    },
    Tool {
        name: "browser_clear",
        title: "Clear a field",
        description: "Empties a text field (frameworks see input and change events).",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "clear"),
    },
    Tool {
        name: "browser_drag",
        title: "Drag and drop",
        description: "Drags the `from` element onto the `to` element; works with HTML drag and drop and with pointer-based drag libraries.",
        schema: || with_id(json!({ "from": { "type": "string", "description": TARGET }, "to": { "type": "string", "description": TARGET } }), &["from", "to"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "drag"),
    },
    Tool {
        name: "browser_upload",
        title: "Upload files",
        description: "Puts files (absolute paths) on a file input, or on the file picker that clicking `target` opens.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "files": { "type": "array", "items": { "type": "string" } } }), &["target", "files"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "upload"),
    },
    Tool {
        name: "browser_download",
        title: "Download",
        description: "Clicks `target` and waits for the file it downloads, answering with its path. `dir` (absolute) sets the download folder; with only `dir`, nothing is clicked.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET }, "dir": { "type": "string" } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "download"),
    },
    Tool {
        name: "browser_get",
        title: "Read an element",
        description: "Reads `what` of `target`: text, html, value, attr (with `name`) or box; or the page's url or title (no target).",
        schema: || with_id(json!({ "what": { "type": "string", "enum": ["text", "html", "value", "attr", "box", "url", "title"] }, "target": { "type": "string", "description": TARGET }, "name": { "type": "string", "description": "The attribute, for attr." } }), &["what"]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "get"),
    },
    Tool {
        name: "browser_is",
        title: "Check an element's state",
        description: "Whether `target` is visible, enabled, checked, focused or editable; data.value is true or false.",
        schema: || with_id(json!({ "what": { "type": "string", "enum": ["visible", "enabled", "checked", "focused", "editable"] }, "target": { "type": "string", "description": TARGET } }), &["what", "target"]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "is"),
    },
    Tool {
        name: "browser_find",
        title: "Find elements",
        description: "Finds up to 20 elements `by` role (with an optional accessible `name`), text, label, placeholder or testid, and gives each a ref to act on. Quicker than a whole snapshot on long pages.",
        schema: || with_id(json!({ "by": { "type": "string", "enum": ["role", "text", "label", "placeholder", "testid"] }, "value": { "type": "string" }, "name": { "type": "string" } }), &["by", "value"]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "find"),
    },
    Tool {
        name: "browser_highlight",
        title: "Highlight an element",
        description: "Outlines an element in the person's live picture for 3 seconds, to point at it.",
        schema: || with_id(json!({ "target": { "type": "string", "description": TARGET } }), &["target"]),
        read_only: true,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "highlight"),
    },
    Tool {
        name: "browser_mouse",
        title: "Mouse",
        description: "Moves, presses (down), releases (up) or clicks the mouse at page coordinates `x`, `y`, or turns the wheel by `dy`/`dx`. For canvases and custom widgets; prefer refs elsewhere.",
        schema: || with_id(json!({ "action": { "type": "string", "enum": ["move", "down", "up", "click", "wheel"] }, "x": { "type": "number" }, "y": { "type": "number" }, "dx": { "type": "number" }, "dy": { "type": "number" } }), &["action"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "mouse"),
    },
    Tool {
        name: "browser_emulate",
        title: "Emulate a device or network",
        description: "Sets any of: `device` (a preset such as iphone-16, iphone-se, pixel-9, galaxy-s24, ipad-air, ipad-pro, laptop, or desktop to go back), a custom `width`/`height`/`dpr`/`touch`/`user_agent`, `offline`, `color_scheme` (light, dark, none) and `reduced_motion` (reduce, no-preference, none). With nothing, answers what's emulated now.",
        schema: || with_id(json!({ "device": { "type": "string" }, "width": { "type": "integer" }, "height": { "type": "integer" }, "dpr": { "type": "number" }, "touch": { "type": "boolean" }, "user_agent": { "type": "string" }, "offline": { "type": "boolean" }, "color_scheme": { "type": "string", "enum": ["light", "dark", "none"] }, "reduced_motion": { "type": "string", "enum": ["reduce", "no-preference", "none"] } }), &[]),
        read_only: false,
        destructive: false,
        run: super::browser::emulate,
    },
    Tool {
        name: "browser_auth",
        title: "Headers and HTTP sign-in",
        description: "Sets `headers` (an object; an empty value removes one) sent with every request, and an HTTP sign-in (`user`, `password`) for sites that ask, on the feature's browser profile. Kept in the keychain; values never appear in logs or replies. `clear` removes both first.",
        schema: || with_id(json!({ "headers": { "type": "object", "additionalProperties": { "type": "string" } }, "user": { "type": "string" }, "password": { "type": "string" }, "clear": { "type": "boolean" } }), &[]),
        read_only: false,
        destructive: false,
        run: super::browser::auth,
    },
    Tool {
        name: "browser_clipboard",
        title: "Page clipboard",
        description: "Reads the page's clipboard (what it copied), or writes `text` to it for the page to paste. The Mac's own clipboard is never touched.",
        schema: || with_id(json!({ "text": { "type": "string" } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "clipboard"),
    },
    Tool {
        name: "browser_dialog",
        title: "Answer a dialog",
        description: "Accepts (with optional prompt `text`) or dismisses the alert, confirm or prompt the page opened. Commands say when one is waiting.",
        schema: || with_id(json!({ "accept": { "type": "boolean" }, "text": { "type": "string" } }), &["accept"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "dialog"),
    },
    Tool {
        name: "browser_storage",
        title: "Local and session storage",
        description: "get, set, remove, clear or list keys of localStorage (`area` local) or sessionStorage (session). Only on localhost or the preview.",
        schema: || with_id(json!({ "area": { "type": "string", "enum": ["local", "session"] }, "op": { "type": "string", "enum": ["get", "set", "remove", "clear", "list"] }, "key": { "type": "string" }, "value": { "type": "string" } }), &["area", "op"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "storage"),
    },
    Tool {
        name: "browser_profile",
        title: "Browser profiles",
        description: "The repository's browser profiles, each with its own sign-ins and cookies: list, create `name`, use `name` (reopens the page on it), clone into a new `name` (from `from`, default the current) or delete `name`. `default` is the feature's own. A profile runs in one feature's browser at a time.",
        schema: || with_id(json!({ "action": { "type": "string", "enum": ["list", "create", "use", "clone", "delete"] }, "name": { "type": "string" }, "from": { "type": "string" } }), &["action"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::browser::run(s, a, "profile"),
    },
    Tool {
        name: "terminal_list",
        title: "List terminals",
        description: "The terminals open in a feature's folder, one row per pane: pane id, tab, kind (shell or an agent), title, state (running, exited, closed) and which one has focus. The person sees the same panes in the feature's Terminal.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: super::terminal::list,
    },
    Tool {
        name: "terminal_read",
        title: "Read a terminal",
        description: "What a pane shows as plain text, secrets masked: the last `lines` lines (default 200, at most 2000), whether its program still runs, its exit code and `end`, the pane's byte count. Pass an earlier `end` as `after` to read only what was printed since.",
        schema: || schema(json!({ "pane": { "type": "string", "description": PANE }, "lines": { "type": "integer", "minimum": 1, "maximum": 2000 }, "after": { "type": "integer", "minimum": 0, "description": "Only output past this byte count (an `end` from terminal_send or terminal_read)." } }), &["pane"]),
        read_only: true,
        destructive: false,
        run: super::terminal::read,
    },
    Tool {
        name: "terminal_send",
        title: "Type into a terminal",
        description: "Types `text` into a pane and presses Enter (`enter: false` leaves it unsent; send \"\\u0003\" for Ctrl-C). At most 16 KB a call. It runs in the feature's folder with the person's shell, so only run what the task needs. Answers with `end`; pass it to terminal_wait as `after` to wait for what the command prints.",
        schema: || schema(json!({ "pane": { "type": "string", "description": PANE }, "text": { "type": "string" }, "enter": { "type": "boolean", "description": "Press Enter after the text (default true)." } }), &["pane", "text"]),
        read_only: false,
        destructive: false,
        run: super::terminal::send,
    },
    Tool {
        name: "terminal_wait",
        title: "Wait for a terminal",
        description: "Waits until a pane prints `text`, its program ends (`exit: true`), or it has been quiet for `idle_seconds` (the default, 2 seconds, when nothing else is asked). Pass `after` (the `end` from terminal_send) so earlier output doesn't count. Answers with `reason` (text, exit, idle, exited, timeout) and the output since `after`. Capped at 300 seconds; call again to keep waiting.",
        schema: || {
            schema(
                json!({
                    "pane": { "type": "string", "description": PANE },
                    "text": { "type": "string", "description": "Text that must show." },
                    "exit": { "type": "boolean", "description": "Wait for the program to end." },
                    "idle_seconds": { "type": "number", "minimum": 0.2, "maximum": 600 },
                    "after": { "type": "integer", "minimum": 0 },
                    "timeout_seconds": { "type": "number", "minimum": 1, "maximum": 300, "description": "Default 60." },
                    "lines": { "type": "integer", "minimum": 1, "maximum": 2000 }
                }),
                &["pane"],
            )
        },
        read_only: true,
        destructive: false,
        run: super::terminal::wait,
    },
    Tool {
        name: "terminal_create",
        title: "Open a terminal",
        description: "Opens a new terminal tab in the feature's folder: a login shell, or an interactive agent with `agent`. `title` names the pane. Answers with its pane id. A feature holds at most 24 panes.",
        schema: || with_id(json!({ "agent": { "type": "string", "enum": ["claude", "codex"] }, "title": { "type": "string" } }), &[]),
        read_only: false,
        destructive: false,
        run: super::terminal::create,
    },
    Tool {
        name: "terminal_split",
        title: "Split a terminal",
        description: "Splits `pane` (the focused pane when left out) to the right or down and starts a shell, or an agent, in the new half. Answers with the new pane id.",
        schema: || with_id(json!({ "pane": { "type": "string", "description": PANE }, "direction": { "type": "string", "enum": ["right", "down"] }, "agent": { "type": "string", "enum": ["claude", "codex"] } }), &[]),
        read_only: false,
        destructive: false,
        run: super::terminal::split,
    },
    Tool {
        name: "terminal_close",
        title: "Close a terminal",
        description: "Closes one pane and stops what runs in it; its output is gone. Only close panes you opened, or after the person agreed.",
        schema: || with_id(json!({ "pane": { "type": "string", "description": PANE }, "confirm": { "type": "boolean", "description": CONFIRM } }), &["pane", "confirm"]),
        read_only: false,
        destructive: true,
        run: super::terminal::close,
    },
    Tool {
        name: "device_list",
        title: "List devices",
        description: "The iOS simulators, Android emulators and Android devices this Mac sees, with which are booted and which one the feature is attached to. Agents can't boot a device: when none is running, ask the person to boot one in the feature's Device pane.",
        schema: || with_id(json!({}), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::device::run(s, a, "list"),
    },
    Tool {
        name: "device_attach",
        title: "Attach a device",
        description: "Attaches the feature to a booted device by id or name (the only booted one when left out). The person watches it live in the feature's Device pane and can take over. Then call device_snapshot.",
        schema: || with_id(json!({ "device": { "type": "string", "description": "A device id or name from device_list." } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "attach"),
    },
    Tool {
        name: "device_snapshot",
        title: "Snapshot the screen",
        description: "The device's screen as an accessibility tree, one line per element: role, label, value and a ref like [ref=e3]. Act on elements by ref with device_tap, so you don't need to see the picture. Refs change when the screen does; take a snapshot again after acting. `interactive` keeps only controls.",
        schema: || with_id(json!({ "interactive": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::device::run(s, a, "snapshot"),
    },
    Tool {
        name: "device_tap",
        title: "Tap",
        description: "Taps an element by `target` (a ref from device_snapshot like e3, or its exact label) or a position: `x` and `y` from 0 to 1, measured from the top left of the screen as it is turned now. `hold_ms` makes it a long press.",
        schema: || with_id(json!({ "target": { "type": "string" }, "x": { "type": "number", "minimum": 0, "maximum": 1 }, "y": { "type": "number", "minimum": 0, "maximum": 1 }, "hold_ms": { "type": "integer", "minimum": 300, "maximum": 10000 } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "tap"),
    },
    Tool {
        name: "device_type",
        title: "Type",
        description: "Types text at the focused field; tap the field first. Press enter with device_button.",
        schema: || with_id(json!({ "text": { "type": "string" } }), &["text"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "type"),
    },
    Tool {
        name: "device_gesture",
        title: "Gesture",
        description: "A swipe from (x1, y1) to (x2, y2) in 0..1 positions (kind swipe, `duration_ms` for a slow drag), or a long press at x, y (kind long_press). kind pinch answers that idb and adb can't send two fingers.",
        schema: || {
            with_id(
                json!({
                    "kind": { "type": "string", "enum": ["swipe", "long_press", "pinch"] },
                    "x1": { "type": "number" }, "y1": { "type": "number" }, "x2": { "type": "number" }, "y2": { "type": "number" },
                    "x": { "type": "number" }, "y": { "type": "number" },
                    "duration_ms": { "type": "integer", "minimum": 50, "maximum": 5000 },
                    "scale": { "type": "number" }
                }),
                &[],
            )
        },
        read_only: false,
        destructive: false,
        run: super::device::gesture,
    },
    Tool {
        name: "device_button",
        title: "Press a button",
        description: "Presses a hardware button: home, lock, enter and backspace on both; back, recents, volume_up, volume_down and menu on Android; side and siri on a simulator.",
        schema: || with_id(json!({ "name": { "type": "string" } }), &["name"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "button"),
    },
    Tool {
        name: "device_rotate",
        title: "Rotate",
        description: "Turns the device to portrait or landscape (the other one when `to` is left out). Android only: simctl and idb can't turn a simulator.",
        schema: || with_id(json!({ "to": { "type": "string", "enum": ["portrait", "landscape"] } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "rotate"),
    },
    Tool {
        name: "device_open_url",
        title: "Open a URL",
        description: "Opens a web address or an app deep link (myapp://path) on the device.",
        schema: || with_id(json!({ "url": { "type": "string" } }), &["url"]),
        read_only: false,
        destructive: false,
        run: |s, a| super::device::run(s, a, "open_url"),
    },
    Tool {
        name: "device_install",
        title: "Install a build",
        description: "Installs a built .app (simulator) or .apk from the feature folder and starts it when its bundle id can be read. Start an installed app with `app` instead of `path`.",
        schema: || with_id(json!({ "path": { "type": "string", "description": "The build, relative to the feature folder or absolute." }, "app": { "type": "string", "description": "A bundle id or package name to start, like com.acme.shop." } }), &[]),
        read_only: false,
        destructive: false,
        run: |s, a| if a.get("path").is_some() { super::device::run(s, a, "install") } else { super::device::run(s, a, "launch") },
    },
    Tool {
        name: "device_screenshot",
        title: "Screenshot the device",
        description: "Saves a picture of the device's screen and answers with its path (`path` to choose where; `inline: true` also returns the image).",
        schema: || with_id(json!({ "path": { "type": "string" }, "inline": { "type": "boolean" } }), &[]),
        read_only: true,
        destructive: false,
        run: super::device::screenshot,
    },
    Tool {
        name: "device_wait",
        title: "Wait for the screen",
        description: "Waits until `text` shows on the device's screen, or until `gone` is no longer there (default 10 seconds, at most 60).",
        schema: || with_id(json!({ "text": { "type": "string" }, "gone": { "type": "string" }, "timeout_seconds": { "type": "number", "minimum": 0.2, "maximum": 60 } }), &[]),
        read_only: true,
        destructive: false,
        run: |s, a| super::device::run(s, a, "wait"),
    },
    Tool {
        name: "guide",
        title: "Threadline guide",
        description: "The full operating manual: the workflow, every tool and command, examples and what errors mean. Read it once before driving Threadline.",
        schema: || json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        read_only: true,
        destructive: false,
        run: |_, _| Ok(Reply::new(tl_core::orchestration::AGENT_GUIDE, Value::Null)),
    },
];

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn list() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "title": t.title,
                "description": t.description,
                "inputSchema": (t.schema)(),
                "annotations": { "title": t.title, "readOnlyHint": t.read_only, "destructiveHint": t.destructive, "idempotentHint": t.read_only, "openWorldHint": t.destructive },
            })
        })
        .collect()
}

pub fn call(session: &mut Session, tool: &Tool, args: &Value) -> Value {
    if tool.destructive && args.get("confirm").and_then(Value::as_bool) != Some(true) {
        let f = Fail::new("needs_confirm", format!("{} changes what others see and can't be undone from here.", tool.title))
            .with_fix("Ask the person, then call it again with confirm: true.");
        return failure(&f);
    }
    match (tool.run)(session, args) {
        Ok(reply) => {
            let mut content = vec![json!({ "type": "text", "text": reply.text })];
            if !reply.data.is_null() {
                content.push(json!({ "type": "text", "text": reply.data.to_string() }));
            }
            if let Some((mime, data)) = reply.image {
                content.push(json!({ "type": "image", "mimeType": mime, "data": data }));
            }
            let structured = match reply.data {
                Value::Object(_) => reply.data,
                Value::Null => json!({ "text": content[0]["text"] }),
                other => json!({ "result": other }),
            };
            json!({ "content": content, "structuredContent": structured, "isError": false })
        }
        Err(f) => failure(&f),
    }
}

fn failure(f: &Fail) -> Value {
    json!({ "content": [{ "type": "text", "text": f.text() }], "structuredContent": { "error": f.json() }, "isError": true })
}

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn need<'a>(args: &'a Value, key: &str) -> Result<&'a str, Fail> {
    text(args, key).ok_or_else(|| Fail::usage(format!("Pass {key}.")).with_fix("See the tool's input schema."))
}

fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn number(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64)
}

fn agent(args: &Value) -> Result<Option<String>, Fail> {
    text(args, "agent").map(place::agent).transpose().map_err(Fail::usage)
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

fn tail(s: &str, lines: usize) -> String {
    let all: Vec<&str> = s.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// The action that moves the feature on, named by the tool to use.
pub fn next(f: &FeatureView) -> &'static str {
    if f.asked.is_some() {
        return "answer the agent (reply_to_agent)";
    }
    if f.shipped.as_ref().is_some_and(|s| s.landed()) {
        return "nothing: it landed";
    }
    if !f.spec_approved {
        return if f.questions.iter().any(|q| q.answer.is_none()) { "answer the spec questions (answer_spec_question), then approve_spec" } else { "review and approve the spec (approve_spec)" };
    }
    if f.design.as_ref().is_some_and(|d| d.rounds.iter().any(|r| r.running)) {
        return "wait for the designs (wait_for)";
    }
    if f.design.as_ref().is_some_and(|d| d.approved.is_none() && !d.skipped && d.rounds.iter().any(|r| !r.variants.is_empty())) && !f.build_started {
        return "pick a design (pick_design)";
    }
    match &f.last_run {
        None => "start the build (send_message)",
        Some(r) if r.running => "wait for the agent (wait_for)",
        Some(r) if r.end == Some(tl_core::RunEnd::Failed) => "read what went wrong (read_thread) and send a fix (send_message)",
        Some(r) if r.ok == Some(false) => "the last run was stopped before it finished: send the next message (send_message) to go on",
        Some(_) if f.shipped.is_some() => "the pull request is open; merge it when the person says so (merge_pr)",
        Some(_) => match &f.checks {
            Some(c) if c.running => "wait for the checks (run_checks)",
            Some(c) if c.ok == Some(false) && !c.stale => "fix the failing checks (send_message)",
            Some(c) if c.ok == Some(true) && !c.stale => "ship it when the person agrees (ship)",
            _ => "review the changes (get_diff) and run the checks (run_checks)",
        },
    }
}

fn brief(f: &FeatureView) -> Value {
    json!({
        "id": f.id,
        "title": f.title,
        "state": WorkState::of(f).as_str(),
        "step": show::step(f),
        "next": next(f),
        "agent": f.last_run.as_ref().map(|r| r.agent.clone()),
        "parent": f.parent,
        "updated_ms": f.updated_ms,
    })
}

fn list_repos(s: &mut Session, _: &Value) -> Result<Reply, Fail> {
    let repos = s.recent()?;
    let text = if repos.is_empty() { "No repositories yet. Pass repo: \"/path\" to any tool to add one.".to_string() } else { repos.iter().map(|r| format!("{} · {} · {}", r.name, r.branch, r.path)).collect::<Vec<_>>().join("\n") };
    Ok(Reply::new(text, json!({ "repos": repos })))
}

fn repos_for(s: &mut Session, args: &Value) -> Result<Vec<(String, String)>, Fail> {
    if text(args, "repo").is_some() {
        let path = s.repo(args)?;
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        return Ok(vec![(name, path)]);
    }
    Ok(s.recent()?.into_iter().map(|r| (r.name, r.path)).collect())
}

const ORDER: [&str; 7] = ["needs_you", "working", "failed", "paused", "waiting", "queued", "done"];

fn all_work(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let mut rows: Vec<Value> = Vec::new();
    let mut problems = Vec::new();
    for (name, path) in repos_for(s, args)? {
        match s.call(Request::FeaturesList { repo: path.clone() }).and_then(parse::<Vec<FeatureView>>) {
            Ok(list) => {
                for f in list.iter().filter(|f| !f.shipped.as_ref().is_some_and(|x| x.landed())) {
                    let mut row = brief(f);
                    row["repo"] = json!(name);
                    row["repo_path"] = json!(path);
                    rows.push(row);
                }
            }
            Err(e) => problems.push(json!({ "repo": name, "error": e.message })),
        }
    }
    let rank = |r: &Value| ORDER.iter().position(|o| r["state"] == *o).unwrap_or(ORDER.len());
    rows.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b["updated_ms"].as_i64().cmp(&a["updated_ms"].as_i64())));
    let mut text = String::new();
    for state in ORDER {
        let group: Vec<&Value> = rows.iter().filter(|r| r["state"] == state).collect();
        if group.is_empty() {
            continue;
        }
        text.push_str(&format!("{} ({})\n", state.replace('_', " "), group.len()));
        for r in group {
            text.push_str(&format!("  {} {} · {} · {} · next: {}\n", r["repo"].as_str().unwrap_or(""), r["id"].as_str().unwrap_or(""), r["title"].as_str().unwrap_or(""), r["step"].as_str().unwrap_or(""), r["next"].as_str().unwrap_or("")));
        }
    }
    if rows.is_empty() {
        text = "No features in progress. Start one with create_feature.".into();
    }
    for p in &problems {
        text.push_str(&format!("\nCouldn't read {}: {}", p["repo"].as_str().unwrap_or(""), p["error"].as_str().unwrap_or("")));
    }
    Ok(Reply::new(text.trim_end().to_string(), json!({ "features": rows, "problems": problems })))
}

fn done_inbox(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let mut items: Vec<Value> = Vec::new();
    for (name, path) in repos_for(s, args)? {
        if let Ok(Value::Array(list)) = s.call(Request::WorkFinished { repo: path.clone() }) {
            for mut item in list {
                item["repo"] = json!(name);
                items.push(item);
            }
        }
    }
    items.sort_by(|a, b| b["at_ms"].as_i64().cmp(&a["at_ms"].as_i64()));
    items.truncate(number(args, "limit").unwrap_or(30) as usize);
    let text = if items.is_empty() {
        "Nothing finished in the last two weeks.".to_string()
    } else {
        items
            .iter()
            .map(|i| {
                let what = i["feature"].as_str().map(|f| format!("{f} ")).unwrap_or_default();
                let url = i["url"].as_str().map(|u| format!(" · {u}")).unwrap_or_default();
                format!("{} {} {what}{} · {} {}{url}", if i["ok"] == true { "✓" } else { "✗" }, i["repo"].as_str().unwrap_or(""), i["title"].as_str().unwrap_or(""), i["kind"].as_str().unwrap_or(""), i["detail"].as_str().unwrap_or(""))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Reply::new(text, json!({ "items": items })))
}

fn create_feature(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let description = need(args, "description")?.to_string();
    let agent = agent(args)?;
    let repo = s.repo(args)?;
    let from = text(args, "from").map(str::to_string);
    let only = args.get("only").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>());
    let mut repos = Vec::new();
    for other in args.get("repos").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        repos.push(tl_core::project::RepoPick { repo: s.repo(&json!({ "repo": other }))?, from: None });
    }
    let mut f: FeatureView = parse(s.call(Request::FeatureCreate { repo: repo.clone(), description, from, on: None, only, repos: (!repos.is_empty()).then_some(repos) })?)?;
    if let Some(message) = text(args, "message") {
        f = parse(s.call(Request::SpecApprove { repo: repo.clone(), id: f.id.clone() })?)?;
        f = parse(s.call(Request::MessageSend { repo, id: f.id.clone(), text: message.to_string(), agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    }
    let open = f.questions.iter().filter(|q| q.answer.is_none()).count();
    let text = format!("Created {} · {}\nNext: {}{}", f.id, f.title, next(&f), if open > 0 { format!(" ({open} open questions)") } else { String::new() });
    Ok(Reply::new(text, detail(&f, None)))
}

fn detail(f: &FeatureView, w: Option<&WorkersView>) -> Value {
    let mut v = brief(f);
    let design = f.design.as_ref().map(|d| {
        json!({
            "screen": d.screen,
            "approved": d.approved.as_ref().map(|a| a.key.clone()),
            "skipped": d.skipped,
            "rounds": d.rounds.iter().map(|r| json!({ "round": r.round, "brief": r.brief, "running": r.running, "options": r.variants.iter().map(|o| json!({ "key": o.key, "title": o.title, "path": o.path })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        })
    });
    let extra = json!({
        "status": f.status_line,
        "spec_approved": f.spec_approved,
        "spec": f.spec,
        "criteria": f.criteria,
        "done_when": f.done_when,
        "questions": f.questions.iter().map(|q| json!({ "id": q.id, "question": q.question, "options": q.options, "answer": q.answer })).collect::<Vec<_>>(),
        "design": design,
        "checks": f.checks.as_ref().map(|c| json!({ "command": c.command, "running": c.running, "ok": c.ok, "stale": c.stale, "output_tail": tail(&c.output, 20) })),
        "files": f.files,
        "asked": f.asked.as_ref().map(|a| a.text.clone()),
        "said": w.and_then(|w| w.lead.said.clone()),
        "folder": f.last_run.as_ref().map(|r| r.worktree.clone()),
        "branch": f.last_run.as_ref().map(|r| r.branch.clone()),
        "running": f.last_run.as_ref().is_some_and(|r| r.running),
        "queued_messages": f.queued.len(),
        "workers": f.workers,
        "shipped": f.shipped.as_ref().map(|x| json!({ "method": x.method, "target": x.target, "url": x.url, "merged": x.merged_ms.is_some(), "closed": x.closed, "failing": x.failing })),
    });
    if let (Value::Object(a), Value::Object(b)) = (&mut v, extra) {
        a.extend(b);
    }
    v
}

fn get_feature(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let f = s.feature(&repo, &id)?;
    let w: Option<WorkersView> = s.call(Request::WorkersGet { repo, id }).ok().and_then(|v| serde_json::from_value(v).ok());
    let v = detail(&f, w.as_ref());
    let mut text = format!("{} · {}\n{} · {} · next: {}\n", f.id, f.title, v["state"].as_str().unwrap_or(""), show::step(&f), next(&f));
    for q in f.questions.iter().filter(|q| q.answer.is_none()) {
        text.push_str(&format!("Question {}: {}{}\n", q.id, q.question, if q.options.is_empty() { String::new() } else { format!(" (options: {})", q.options.join(" / ")) }));
    }
    if let Some(a) = &f.asked {
        text.push_str(&format!("The agent asks: {}\n", a.text));
    }
    if let Some(said) = v["said"].as_str() {
        text.push_str(&format!("Last reply: {}\n", clip(said, 600)));
    }
    if !f.files.is_empty() {
        text.push_str(&format!("{} files changed\n", f.files.len()));
    }
    Ok(Reply::new(text.trim_end().to_string(), v))
}

fn feature_reply(f: &FeatureView, head: String) -> Reply {
    Reply::new(format!("{head}\nNext: {}", next(f)), brief(f))
}

fn edit_spec(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let body = need(args, "spec")?.to_string();
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::SpecEdit { repo, id: id.clone(), body, base: None })?)?;
    Ok(feature_reply(&f, format!("{id} spec saved.")))
}

fn answer_question(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let question = need(args, "question")?.to_string();
    let answer = need(args, "answer")?.to_string();
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::SpecAnswer { repo, id: id.clone(), question, answer })?)?;
    let open = f.questions.iter().filter(|q| q.answer.is_none()).count();
    Ok(feature_reply(&f, format!("Answered. {open} questions left on {id}.")))
}

fn approve_spec(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::SpecApprove { repo, id: id.clone() })?)?;
    Ok(feature_reply(&f, format!("{id} spec approved.")))
}

fn draft_designs(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let brief = need(args, "brief")?.to_string();
    let references = args.get("references").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    let repo = s.repo(args)?;
    let set = args.get("design_set").and_then(Value::as_str).map(str::to_string);
    let f: FeatureView = parse(s.call(Request::DesignStart { repo, id: id.clone(), brief, allow_commands: None, references, set })?)?;
    Ok(feature_reply(&f, format!("Drafting designs for {id}. wait_for it, then get_feature shows the options.")))
}

fn pick_design(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    if flag(args, "skip") {
        let f: FeatureView = parse(s.call(Request::DesignSkip { repo, id: id.clone() })?)?;
        return Ok(feature_reply(&f, format!("{id} goes on without a design.")));
    }
    let key = need(args, "key")?.to_string();
    let f = s.feature(&repo, &id)?;
    let round = match number(args, "round") {
        Some(r) => r as u32,
        None => f.design.as_ref().and_then(|d| d.rounds.iter().rev().find(|r| r.variants.iter().any(|v| v.key == key))).map(|r| r.round).ok_or_else(|| Fail::new("rejected", format!("{id} has no design option {key}.")).with_fix("get_feature lists the options under design."))?,
    };
    let f: FeatureView = parse(s.call(Request::DesignApprove { repo, id: id.clone(), round, key: key.clone() })?)?;
    Ok(feature_reply(&f, format!("Picked option {key} of round {round} for {id}.")))
}

fn send_message(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let message = need(args, "message")?.to_string();
    let agent = agent(args)?;
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::MessageSend { repo, id: id.clone(), text: message, agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    let head = if f.queued.is_empty() { format!("Sent to {id} · {}", show::agent_line(&f)) } else { format!("Queued for {id}; it goes to the agent when its current turn ends.") };
    Ok(feature_reply(&f, head))
}

fn reply_to_agent(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let answer = need(args, "answer")?.to_string();
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::WorkerReply { repo, id: id.clone(), answer })?)?;
    Ok(feature_reply(&f, format!("Answered; {id} carries on.")))
}

fn mail_inbox(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let v = s.call(Request::MailInbox { repo, id: id.clone(), read: Some(!flag(args, "peek")) })?;
    let inbox: tl_core::mailbox::Inbox = parse(v.clone())?;
    let lines: Vec<String> = inbox.mail.iter().map(|m| format!("{} → {} {}: {}", m.from.as_ref().map(|f| f.to_string()).unwrap_or_else(|| "you".into()), m.to, m.kind.as_str(), clip(&m.text, 200))).collect();
    let text = if lines.is_empty() { format!("No messages for {id} yet.") } else { format!("{} unread\n{}", inbox.unread, lines.join("\n")) };
    Ok(Reply::new(text, v))
}

fn mail_send(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let from = text(args, "id").map(|_| feature_id(args)).transpose()?;
    let to = feature_id(&json!({ "id": need(args, "to")? }))?;
    let kind = match text(args, "kind").unwrap_or("send") {
        "send" => tl_core::mailbox::MailKind::Send,
        "report" => tl_core::mailbox::MailKind::Report,
        "reply" => tl_core::mailbox::MailKind::Reply,
        other => return Err(Fail::usage(format!("kind takes send, report or reply, not {other}."))),
    };
    let text = need(args, "text")?.to_string();
    let repo = s.repo(args)?;
    let v = s.call(Request::MailSend { repo, from, to, kind, text, reply_to: None })?;
    let mail: tl_core::mailbox::Mail = parse(v.clone())?;
    Ok(Reply::new(format!("Sent to {} · {}", mail.to, crate::mailbox::delivery_text(&mail.delivery)), v))
}

fn seconds(args: &Value) -> u32 {
    number(args, "timeout_seconds").unwrap_or(120).min(600) as u32
}

fn mail_ask(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let from = feature_id(args)?;
    let to = text(args, "to").map(|t| feature_id(&json!({ "id": t }))).transpose()?;
    let question = need(args, "question")?.to_string();
    let repo = s.repo(args)?;
    let v = s.call(Request::MailAsk { repo, from, to, text: question, timeout_s: Some(seconds(args)) })?;
    let text = v.get("answer").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| "No reply yet. It comes as your next message.".into());
    Ok(Reply::new(text, v))
}

fn open_gate(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let question = need(args, "question")?.to_string();
    let options: Vec<String> = args.get("options").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let repo = s.repo(args)?;
    let v = s.call(Request::GateOpen { repo, id, question, options, timeout_s: Some(seconds(args)) })?;
    let text = v.get("choice").and_then(Value::as_str).map(|c| format!("The person decided: {c}")).unwrap_or_else(|| "Waiting on the person's decision. It comes as your next message.".into());
    Ok(Reply::new(text, v))
}

fn stop(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    if flag(args, "workers") {
        let n = s.call(Request::WorkersStop { repo, id: id.clone() })?;
        return Ok(Reply::new(format!("Stopped {} agents in {id} and its workers.", n.as_u64().unwrap_or(0)), json!({ "stopped": n })));
    }
    s.call(Request::RunStop { repo, id: id.clone() })?;
    Ok(Reply::new(format!("Stopped {id}."), json!({ "stopped": 1 })))
}

fn wait_for(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let ids: Vec<FeatureId> = match args.get("ids") {
        Some(Value::Array(list)) => list.iter().map(|v| feature_id(&json!({ "id": v }))).collect::<Result<_, _>>()?,
        Some(one @ Value::String(_)) => vec![feature_id(&json!({ "id": one }))?],
        _ => return Err(Fail::usage("Pass ids, like [\"FEAT-3\"].")),
    };
    if ids.is_empty() {
        return Err(Fail::usage("Pass ids, like [\"FEAT-3\"]."));
    }
    let until = text(args, "until").unwrap_or("settled").to_string();
    crate::want(&until, WorkState::Done)?;
    let any = flag(args, "any");
    let timeout = Duration::from_secs(number(args, "timeout_seconds").unwrap_or(120).clamp(1, 600));
    let repo = s.repo(args)?;
    let started = Instant::now();
    loop {
        let mut rows = Vec::new();
        for id in &ids {
            let f = s.feature(&repo, id)?;
            rows.push((WorkState::of(&f), brief(&f), f.asked.as_ref().map(|a| a.text.clone())));
        }
        let matched: Vec<bool> = rows.iter().map(|(st, _, _)| crate::want(&until, *st)).collect::<Result<_, _>>()?;
        let met = if any { matched.iter().any(|m| *m) } else { matched.iter().all(|m| *m) };
        let asking = until != "working" && rows.iter().any(|(st, _, _)| *st == WorkState::NeedsYou);
        let timed_out = started.elapsed() >= timeout;
        if met || asking || timed_out {
            let mut text = String::new();
            for (st, b, q) in &rows {
                text.push_str(&format!("{} {}{}\n", b["id"].as_str().unwrap_or(""), show::state_word(*st), q.as_deref().map(|q| format!(" · asks: {q}")).unwrap_or_default()));
            }
            if !met && !asking {
                text.push_str("Still going; call wait_for again to keep waiting.\n");
            }
            let features: Vec<Value> = rows.into_iter().map(|(_, mut b, q)| {
                b["question"] = json!(q);
                b
            }).collect();
            return Ok(Reply::new(text.trim_end().to_string(), json!({ "met": met, "timed_out": !met && !asking, "features": features })));
        }
        s.idle(timeout.saturating_sub(started.elapsed()).min(Duration::from_secs(5)))?;
    }
}

const QUIET: [&str; 8] = ["agent_usage", "agent_context", "run_model", "run_account", "agent_session", "message_queue_edited", "message_queue_reordered", "feature_seen"];
const KEEP: [&str; 20] = ["text", "body", "title", "description", "tool", "target", "ok", "summary", "command", "error", "reason", "question", "answer", "agent", "purpose", "url", "method", "brief", "key", "output"];

fn entry(e: &Value) -> Option<Value> {
    let kind = e.get("kind")?;
    let ty = kind.get("type")?.as_str()?;
    if QUIET.contains(&ty) {
        return None;
    }
    let mut out = Map::new();
    out.insert("seq".into(), e["seq"].clone());
    out.insert("at_ms".into(), e["at_ms"].clone());
    out.insert("type".into(), json!(ty));
    if let Value::Object(fields) = kind {
        for k in KEEP {
            match fields.get(k) {
                Some(Value::String(s)) => {
                    out.insert(k.into(), json!(clip(s, 1500)));
                }
                Some(v @ (Value::Bool(_) | Value::Number(_))) => {
                    out.insert(k.into(), v.clone());
                }
                _ => {}
            }
        }
    }
    Some(Value::Object(out))
}

fn line(e: &Value) -> String {
    let ty = e["type"].as_str().unwrap_or("");
    let said = e["text"].as_str().or(e["body"].as_str()).or(e["summary"].as_str()).or(e["question"].as_str()).unwrap_or("");
    match ty {
        "message_sent" => format!("You: {}", clip(said, 300)),
        "agent_text" => format!("Agent: {}", clip(said, 300)),
        "agent_tool" => format!("  · {} {}", e["tool"].as_str().unwrap_or(""), clip(e["target"].as_str().unwrap_or(""), 120)),
        _ if !said.is_empty() => format!("[{ty}] {}", clip(said, 200)),
        _ => format!("[{ty}]{}", e["ok"].as_bool().map(|ok| if ok { " ok" } else { " failed" }).unwrap_or("")),
    }
}

fn read_thread(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let events = s.call(Request::FeatureThread { repo, id: id.clone() })?;
    let all: Vec<Value> = events.as_array().map(|a| a.iter().filter_map(entry).collect()).unwrap_or_default();
    let limit = number(args, "limit").unwrap_or(40) as usize;
    let shown = all[all.len().saturating_sub(limit)..].to_vec();
    let text = if shown.is_empty() { format!("{id} has no history yet.") } else { format!("{id} · last {} of {} entries\n{}", shown.len(), all.len(), shown.iter().map(line).collect::<Vec<_>>().join("\n")) };
    Ok(Reply::new(text, json!({ "id": id, "total": all.len(), "entries": shown })))
}

fn get_changes(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let f = s.feature(&repo, &id)?;
    let (added, removed) = f.files.iter().fold((0, 0), |(a, r), c| (a + c.added, r + c.removed));
    let mut text = if f.files.is_empty() { format!("{id} has no changes yet.") } else { format!("{id} · {} files · +{added} −{removed}", f.files.len()) };
    for c in &f.files {
        text.push_str(&format!("\n  {} +{} −{}", c.path, c.added, c.removed));
    }
    let run = f.last_run.as_ref();
    Ok(Reply::new(text, json!({ "id": id, "files": f.files, "added": added, "removed": removed, "folder": run.map(|r| r.worktree.clone()), "branch": run.map(|r| r.branch.clone()), "base": run.map(|r| r.base.clone()) })))
}

fn get_diff(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let max = number(args, "max_chars").unwrap_or(60_000) as usize;
    let patch = match text(args, "path") {
        Some(path) => match s.call(Request::FeatureDiff { repo, id: id.clone(), path: path.to_string(), ignore_whitespace: None, full: None, since: None })? {
            Value::String(p) => p,
            other => other.get("patch").or(other.get("diff")).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| other.to_string()),
        },
        None => {
            let f = s.feature(&repo, &id)?;
            let run = f.last_run.ok_or_else(|| Fail::new("blocked", format!("{id} has no changes yet.")).with_fix("Start the build with send_message."))?;
            place::diff(&run.worktree, &run.base)?
        }
    };
    let cut = patch.chars().count() > max;
    let shown = if cut { clip(&patch, max) } else { patch.clone() };
    let note = if cut { format!("\n[cut at {max} characters; ask for one file with path]") } else { String::new() };
    let text = if patch.trim().is_empty() { format!("{id} has no changes.") } else { format!("{shown}{note}") };
    Ok(Reply::new(text, json!({ "id": id, "cut": cut, "chars": patch.chars().count() })))
}

fn run_checks(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let command = match text(args, "command") {
        Some(c) => c.to_string(),
        None => s.call(Request::ChecksSuggest { repo: repo.clone(), id: id.clone() })?.as_str().map(str::to_string).ok_or_else(|| {
            Fail::new("blocked", "No checks command set for this repository.").with_fix("Pass command, like \"npm test\", or set one in the repository's settings.")
        })?,
    };
    let mut f: FeatureView = parse(s.call(Request::ChecksRun { repo: repo.clone(), id: id.clone(), command: command.clone() })?)?;
    let wait = Duration::from_secs(number(args, "wait_seconds").unwrap_or(300).min(600));
    let started = Instant::now();
    while f.checks.as_ref().is_some_and(|c| c.running) && started.elapsed() < wait {
        s.idle(Duration::from_secs(2))?;
        f = s.feature(&repo, &id)?;
    }
    let c = f.checks.ok_or("The checks didn't record a result.")?;
    let data = json!({ "id": id, "command": c.command, "running": c.running, "ok": c.ok, "duration_ms": c.duration_ms, "output_tail": tail(&c.output, 40) });
    let text = if c.running {
        format!("Running {command} in {id}. Call run_checks with wait_seconds or get_feature later for the result.")
    } else {
        format!("{} {} ({} s)\n{}", if c.ok == Some(true) { "Passed:" } else { "Failed:" }, c.command, c.duration_ms / 1000, tail(&c.output, 30))
    };
    Ok(Reply::new(text, data))
}

fn ready_text(ready: &Value) -> String {
    let items = ready["items"].as_array().cloned().unwrap_or_default();
    let mut text = format!("Getting this Mac ready ({})", ready["phase"].as_str().unwrap_or(""));
    for i in &items {
        text.push_str(&format!("\n  {} · {}{}", i["title"].as_str().unwrap_or(""), i["status"].as_str().unwrap_or(""), if i["consent"] == true { " · needs the person's OK in the app" } else { "" }));
    }
    if let Some(e) = ready["error"].as_str() {
        text.push_str(&format!("\n{e}"));
    }
    text
}

fn run_map(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let scope = match text(args, "only") {
        Some("failing") => "failing",
        Some("out_of_date") => "stale",
        Some(other) => return Err(Fail::usage(format!("only takes failing or out_of_date, not {other}."))),
        None => "all",
    };
    let goal = match (text(args, "screen"), flag(args, "all")) {
        (Some(screen), false) => json!({ "kind": "screen", "screen": screen }),
        (None, true) => json!({ "kind": "all", "scope": scope }),
        _ => return Err(Fail::usage("Pass screen, or all: true.").with_fix("map_results lists the screens.")),
    };
    let goal = serde_json::from_value(goal).map_err(|e| Fail::from(e.to_string()))?;
    let answer = s.call(Request::MapGetReady { repo: repo.clone(), goal, consent: false })?;
    if answer["go"] != true {
        let ready = answer.pointer("/queue/ready").cloned().unwrap_or(Value::Null);
        return Ok(Reply::new(format!("{}\nThe runs start by themselves once it's ready. Check with get_ready_status.", ready_text(&ready)), json!({ "started": false, "ready": ready })));
    }
    if let Some(screen) = text(args, "screen") {
        s.call(Request::MapRun { repo, screen: screen.to_string() })?;
        return Ok(Reply::new(format!("Running the journeys of {screen}. Read them with map_results screen: \"{screen}\"."), json!({ "started": true, "screen": screen })));
    }
    let scope = serde_json::from_value(json!(scope)).map_err(|e| Fail::from(e.to_string()))?;
    let queue = s.call(Request::MapRunAll { repo, scope })?;
    let screens: Vec<String> = queue.pointer("/batch/items").and_then(Value::as_array).map(|a| a.iter().filter_map(|i| i["screen"].as_str().map(str::to_string)).collect()).unwrap_or_default();
    Ok(Reply::new(format!("Running {} screens one after another: {}.", screens.len(), screens.join(", ")), json!({ "started": true, "screens": screens })))
}

fn tidy_lines(v: &Value) -> String {
    let list = v["proposals"].as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        return if v["running"] == true {
            "The agent is looking for clean-ups; read tidy_suggestions again in a minute.".into()
        } else if let Some(note) = v["note"].as_str() {
            note.to_string()
        } else {
            "No clean-ups waiting. tidy with look: true asks the agent.".into()
        };
    }
    list.iter()
        .map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or_default().to_string();
            let op = p.pointer("/change/op").and_then(Value::as_str).unwrap_or_default().replace('_', " ");
            format!("{} · {} · {op} {}: {} → {} — {}", s("id"), s("group"), s("subject"), s("before"), s("after"), s("reason"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn list_domains(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    match args["find"].as_str().map(str::trim).filter(|q| !q.is_empty()) {
        Some(query) => {
            let v = s.call(Request::DomainsSearch { repo, query: query.to_string(), limit: Some(30) })?;
            Ok(Reply::new(show::domain_hits(&v, "Nothing on the domain map matches."), v))
        }
        None => {
            let v = s.call(Request::DomainsGet { repo })?;
            Ok(Reply::new(show::domains(&v), v))
        }
    }
}

fn get_domain(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let text = |key: &str| args[key].as_str().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let v = s.call(Request::DomainsDomain { repo, id: text("domain").unwrap_or_default(), query: text("find"), method: text("method"), offset: args["offset"].as_u64().map(|o| o as u32) })?;
    Ok(Reply::new(show::domain(&v), v))
}

fn find_endpoint(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let path = args["path"].as_str().unwrap_or_default().trim().to_string();
    let method = args["method"].as_str().map(|m| m.trim().to_uppercase()).filter(|m| !m.is_empty());
    let query = match &method {
        Some(m) => format!("{m} {path}"),
        None => path.clone(),
    };
    let hits = s.call(Request::DomainsSearch { repo: repo.clone(), query, limit: Some(30) })?;
    let endpoints: Vec<&Value> = hits.as_array().into_iter().flatten().filter(|h| h["kind"] == "endpoint").collect();
    let exact: Vec<&Value> = endpoints.iter().copied().filter(|h| h["path"].as_str().is_some_and(|p| p.trim_end_matches('/').eq_ignore_ascii_case(path.trim_end_matches('/')))).collect();
    match (exact.as_slice(), endpoints.as_slice()) {
        ([one], _) | ([], [one]) => {
            let v = s.call(Request::DomainsEndpoint { repo, method: one["method"].as_str().unwrap_or_default().to_string(), path: one["path"].as_str().unwrap_or_default().to_string(), domain: one["domain"].as_str().map(str::to_string), file: one["file"].as_str().map(str::to_string) })?;
            Ok(Reply::new(show::endpoint(&v), v))
        }
        _ => {
            let list = json!(endpoints);
            Ok(Reply::new(show::domain_hits(&list, "No endpoint has that path."), list))
        }
    }
}

fn endpoint_impact(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let id = args["id"].as_str().and_then(tl_core::FeatureId::parse);
    let text = |k: &str| args[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let v = s.call(Request::ApiLinksImpact { repo, id, thread: text("thread"), reference: text("ref"), fresh: Some(true) })?;
    Ok(Reply::new(show::impact(&v), v))
}

fn get_context(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let query = args["query"].as_str().unwrap_or("").to_string();
    let budget = args["budget"].as_u64().map(|b| b.min(u64::from(u32::MAX)) as u32);
    let v = s.call(Request::ContextGet { repo, query, budget })?;
    let brief: tl_core::context::Briefing = serde_json::from_value(v.clone()).map_err(|e| Fail::from(e.to_string()))?;
    Ok(Reply::new(tl_core::context::markdown(&brief), v))
}

fn confluence_status(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let v = match s.repo(args) {
        Ok(repo) => s.call(Request::ConfluenceGet { repo })?,
        Err(_) => json!({ "connection": s.call(Request::ConfluenceConnection)? }),
    };
    Ok(Reply::new(show::confluence_status(&v), v))
}

fn confluence_search(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let v = s.call(Request::ConfluenceFind { query: args["query"].as_str().unwrap_or_default().to_string() })?;
    if let Some(message) = v["issue"]["message"].as_str() {
        return Err(Fail::from(message.to_string()));
    }
    Ok(Reply::new(show::confluence_found(&v), v))
}

fn confluence_read(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let target = args["target"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| Fail::usage("target is a doc path, a page id or a Confluence link."))?.to_string();
    let repo = s.repo(args).ok();
    let v = s.call(Request::ConfluenceRead { repo, target })?;
    Ok(Reply::new(v["markdown"].as_str().unwrap_or_default().trim_end().to_string(), v))
}

fn confluence_publish(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let text = |k: &str| args[k].as_str().filter(|t| !t.trim().is_empty()).map(String::from);
    let path = text("path").ok_or_else(|| Fail::usage("path is the repository doc to publish."))?;
    let confirm = args["confirm"] == true;
    let repo = s.repo(args)?;
    let v = s.call(Request::ConfluencePublish { repo, path, parent: text("parent"), page: text("page"), title: text("title"), confirm })?;
    let mut out = show::confluence_publish(&v);
    if !confirm {
        out.push_str("\n\nNothing was written. Call again with confirm: true to do this.");
    }
    Ok(Reply::new(out, v))
}

fn confluence_comment(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let text = |k: &str| args[k].as_str().filter(|t| !t.trim().is_empty()).map(String::from);
    let path = text("target").ok_or_else(|| Fail::usage("target is a page read from Confluence: its doc path, id, link or title."))?;
    let repo = s.repo(args)?;
    let confirm = args["confirm"] == true;
    let v = match (text("text"), text("resolve")) {
        (Some(body), _) => s.call(Request::ConfluenceComment { repo, path, text: body, reply_to: text("reply_to"), confirm })?,
        (None, Some(id)) => s.call(Request::ConfluenceCommentResolve { repo, path, id, resolved: true, confirm })?,
        (None, None) => s.call(Request::ConfluenceComments { repo, path })?,
    };
    let lines: Vec<String> = v
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| {
            let head = format!("{}{} · {} · {}{}", if c["inline"] == true { "on text " } else { "" }, c["id"].as_str().unwrap_or_default(), c["author"].as_str().unwrap_or_default(), c["text"].as_str().unwrap_or_default().replace('\n', " "), if c["resolved"] == true { " (resolved)" } else { "" });
            let replies = c["replies"].as_array().cloned().unwrap_or_default().into_iter().map(|r| format!("  ↳ {} · {}", r["author"].as_str().unwrap_or_default(), r["text"].as_str().unwrap_or_default().replace('\n', " ")));
            std::iter::once(head).chain(replies).collect::<Vec<_>>()
        })
        .collect();
    Ok(Reply::new(if lines.is_empty() { "No comments on this page.".to_string() } else { lines.join("\n") }, v))
}

fn notion_status(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args).ok();
    let v = match &repo {
        Some(repo) => s.call(Request::NotionGet { repo: repo.clone() })?,
        None => json!({ "connection": s.call(Request::NotionConnection)? }),
    };
    Ok(Reply::new(show::notion_status(&v, repo.as_deref()), v))
}

fn notion_search(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let v = s.call(Request::NotionSearch { query: args["query"].as_str().unwrap_or_default().to_string(), cursor: None })?;
    let found: tl_core::notion::NotionFound = serde_json::from_value(v.clone()).map_err(|e| Fail::from(e.to_string()))?;
    if let Some(issue) = found.issue {
        return Err(Fail::from(issue.message));
    }
    Ok(Reply::new(show::notion_found(&found.items), v))
}

fn notion_read(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let target = args["target"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| Fail::usage("target is a doc path, a page id or a Notion link."))?.to_string();
    let repo = s.repo(args).ok();
    let v = s.call(Request::NotionRead { repo, target })?;
    Ok(Reply::new(v["markdown"].as_str().unwrap_or_default().trim_end().to_string(), v))
}

fn notion_publish(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let only: Option<Vec<String>> = args["paths"].as_array().filter(|a| !a.is_empty()).map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect());
    let v = s.call(Request::NotionPlan { repo: repo.clone(), paths: only })?;
    let plan: tl_core::notion::PublishPlan = serde_json::from_value(v.clone()).map_err(|e| Fail::from(e.to_string()))?;
    if args["confirm"] != true {
        return Ok(Reply::new(format!("{}\n\nNothing was published. Call again with confirm: true to publish this plan.", show::notion_plan(&plan)), v));
    }
    if let Some(issue) = plan.issue {
        return Err(Fail::from(issue.message));
    }
    let wanted: Vec<String> = plan.items.iter().filter(|i| matches!(i.action, tl_core::notion::PlanAction::Create | tl_core::notion::PlanAction::Update)).map(|i| i.path.clone()).collect();
    if wanted.is_empty() {
        return Ok(Reply::new("Nothing to publish: every doc is already in Notion as it is here.".to_string(), v));
    }
    let done = s.call(Request::NotionPublish { repo, paths: wanted, confirm: true, wait: Some(true) })?;
    Ok(Reply::new(show::notion_published(&done), done))
}

const LINEAR_CONFIRM: &str = "Call again with confirm: true to do it, once the person agrees.";

fn linear_ask(args: &Value) -> tl_core::linear::LinearAsk {
    let word = |key: &str| text(args, key).map(str::to_string);
    tl_core::linear::LinearAsk {
        title: word("title"),
        description: args.get("description").and_then(Value::as_str).map(str::to_string),
        state: word("state"),
        priority: word("priority"),
        assignee: word("assignee"),
        labels: args.get("labels").and_then(Value::as_array).map(|a| a.iter().filter_map(|l| l.as_str().map(str::to_string)).collect()),
        team: word("team"),
        parent: word("parent"),
    }
}

/// Where the agent is working, for the issue it means when it names none: its feature's issue, then its branch.
fn linear_hints(s: &mut Session, repo: &str) -> Vec<String> {
    let mut hints = Vec::new();
    if let Ok(id) = place::feature(None)
        && let Ok(feature) = s.feature(repo, &id)
    {
        hints.extend(feature.issue.map(|i| i.key));
    }
    hints.extend(place::branch());
    hints
}

fn linear_issues(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let which = crate::linear::Which { mine: flag(args, "mine"), closed: flag(args, "closed"), state: text(args, "state").map(str::to_string), assignee: text(args, "assignee").map(str::to_string), query: text(args, "query").unwrap_or_default().to_string() };
    let said = crate::linear::list(&mut |req| s.call(req), &repo, &which)?;
    Ok(Reply::new(said.text, said.data))
}

fn linear_issue(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let hints = linear_hints(s, &repo);
    let said = crate::linear::show(&mut |req| s.call(req), &repo, text(args, "key"), &hints)?;
    Ok(Reply::new(said.text, said.data))
}

fn linear_create(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let said = crate::linear::create(&mut |req| s.call(req), &repo, &linear_ask(args), args["confirm"] == true, LINEAR_CONFIRM)?;
    Ok(Reply::new(said.text, said.data))
}

fn linear_update(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let hints = linear_hints(s, &repo);
    let said = crate::linear::update(&mut |req| s.call(req), &repo, text(args, "key"), &hints, &linear_ask(args), args["confirm"] == true, LINEAR_CONFIRM)?;
    Ok(Reply::new(said.text, said.data))
}

fn linear_comment(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let hints = linear_hints(s, &repo);
    let said = crate::linear::comment(&mut |req| s.call(req), &repo, text(args, "key"), &hints, need(args, "body")?, args["confirm"] == true, LINEAR_CONFIRM)?;
    Ok(Reply::new(said.text, said.data))
}

fn release_notes(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = s.call(Request::ReleaseNotes { repo: repo.clone(), since: text(args, "since").map(str::to_string) })?;
    let draft: tl_core::release_notes::NotesDraft = parse(v.clone())?;
    let mut said = tl_core::release_notes::compact(&draft).trim_end().to_string();
    if flag(args, "write") && !draft.items.is_empty() {
        s.call(Request::ReleaseNotesWrite { repo, notes: draft.text.clone() })?;
        said.push_str(&format!("\n\nWritten to {}.", draft.path));
    }
    Ok(Reply::new(said, v))
}

fn ask_docs(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let question = need(args, "question")?.to_string();
    let mut view: tl_core::ask::AskView = parse(s.call(Request::DocsAsk { repo: repo.clone(), question, passages_only: Some(flag(args, "passages_only")) })?)?;
    let started = std::time::Instant::now();
    while view.state == tl_core::ask::AskState::Answering {
        if started.elapsed() > std::time::Duration::from_secs(170) {
            view = parse(s.call(Request::DocsAskStop { repo: repo.clone(), id: view.id.clone() })?)?;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        view = parse(s.call(Request::DocsAsked { repo: repo.clone(), id: view.id.clone() })?)?;
    }
    Ok(Reply::new(tl_core::ask::compact(&view).trim_end().to_string(), serde_json::to_value(&view).unwrap_or_default()))
}

fn docs_check(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = match args["feature"].as_str().filter(|f| !f.is_empty()) {
        Some(f) => {
            let id = tl_core::FeatureId::parse(f).ok_or_else(|| Fail::usage(format!("{f} isn't a feature id.")))?;
            s.call(Request::DocsCheckFeature { repo, id })?
        }
        None => s.call(Request::DocsCheck { repo })?,
    };
    let report: tl_core::doc_check::CheckReport = serde_json::from_value(v.clone()).map_err(|e| Fail::usage(e.to_string()))?;
    Ok(Reply::new(report.compact().trim_end().to_string(), v))
}

fn list_agent_tools(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args).ok();
    let v = s.call(Request::ToolsHubGet { repo })?;
    let text = match args["kind"].as_str().unwrap_or("all") {
        "servers" => crate::tools::servers_text(&v),
        "skills" => crate::tools::skills_text(&v),
        _ => format!("{}\n\n{}", crate::tools::servers_text(&v), crate::tools::skills_text(&v)),
    };
    Ok(Reply::new(text, v))
}

fn list_rules(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = s.call(Request::RulesGet { repo })?;
    let files: Vec<Value> = v["files"].as_array().into_iter().flatten().map(|f| json!({ "path": f["path"], "layer": f["layer"], "kind": f["kind"], "title": f["title"], "rules": f["rules"], "applies": f["applies"], "areas": f["areas"] })).collect();
    Ok(Reply::new(crate::rules_text(&v), json!({ "files": files, "findings": v["findings"].as_array().map(Vec::len).unwrap_or(0), "asks": v["asks"].as_array().map(Vec::len).unwrap_or(0) })))
}

fn work_threads(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = match args["find"].as_str().map(str::trim).filter(|q| !q.is_empty()) {
        Some(query) => s.call(Request::ThreadsFind { repo, query: query.to_string() })?,
        None => s.call(Request::ThreadsList { repo })?,
    };
    Ok(Reply::new(show::threads(&v, "No collected threads. Collecting is turned on per repository in Settings → Work outside Threadline."), v))
}

fn list_ports(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = if args.get("id").is_some_and(|v| !v.is_null()) { Some(feature_id(args)?) } else { None };
    let named = args.get("repo").and_then(Value::as_str).is_some_and(|r| !r.trim().is_empty());
    let repo = if named || id.is_some() { Some(s.repo(args)?) } else { None };
    let v = s.call(Request::PortsGet { repo, id })?;
    let view: tl_core::PortsView = parse(v.clone())?;
    Ok(Reply::new(show::ports(&view, "No ports open."), v))
}

fn find_by_link(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = s.call(Request::LinksFind { repo, query: need(args, "link")?.to_string() })?;
    let found: tl_core::links::LinkFound = parse(v.clone())?;
    Ok(Reply::new(tl_core::links::found_lines(&found), v))
}

fn start_from_link(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let link = need(args, "link")?.to_string();
    let v = s.call(Request::LinksFind { repo: repo.clone(), query: link.clone() })?;
    let found: tl_core::links::LinkFound = parse(v.clone())?;
    if !flag(args, "new") && !found.features.is_empty() {
        return Ok(Reply::new(format!("Already here (pass new: true to start another):\n{}", tl_core::links::found_lines(&found)), v));
    }
    let f: FeatureView = parse(s.call(Request::FeatureFromLink { repo, url: link })?)?;
    let from = f.branch_from.as_ref().map(|b| format!(" on top of {b}")).unwrap_or_default();
    Ok(feature_reply(&f, format!("Started {} · {}{from}", f.id, f.title)))
}

fn references_reply(f: &FeatureView) -> Reply {
    Reply::new(format!("{} links\n{}", f.id, tl_core::links::reference_lines(&f.references)), json!({ "id": f.id, "references": f.references }))
}

fn references(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    Ok(references_reply(&s.feature(&repo, &id)?))
}

fn add_reference(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let title = args.get("title").and_then(Value::as_str).map(str::to_string);
    let f: FeatureView = parse(s.call(Request::ReferencesAdd { repo, id, url: need(args, "url")?.to_string(), title })?)?;
    Ok(references_reply(&f))
}

fn remove_reference(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let f: FeatureView = parse(s.call(Request::ReferencesRemove { repo, id, url: need(args, "url")?.to_string() })?)?;
    Ok(references_reply(&f))
}

fn search_sessions(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let text = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let repo = if flag(args, "all_repos") { None } else { Some(s.repo(args)?) };
    let filters = crate::SearchFilters { agent: text("agent"), role: text("role"), since: text("since"), until: text("until"), cursor: text("cursor"), limit: number(args, "limit").map(|n| n as u32) };
    let q = crate::search_query(text("query").unwrap_or_default(), repo, filters)?;
    let v = s.call(Request::SessionsSearch { search: q })?;
    let page: tl_core::session_search::SessionSearchPage = parse(v.clone())?;
    Ok(Reply::new(tl_core::session_search::compact(&page), v))
}

fn work_thread(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let given = args["thread"].as_str().unwrap_or_default().trim().to_string();
    let found = s.call(Request::ThreadsFind { repo: repo.clone(), query: given.clone() })?;
    let id = match found.as_array().map(Vec::as_slice) {
        Some([one]) => one["id"].as_str().unwrap_or(&given).to_string(),
        _ => given,
    };
    let v = s.call(Request::ThreadsGet { repo, id })?;
    Ok(Reply::new(show::thread(&v), v))
}

fn work_report(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let period = match text(args, "period") {
        None | Some("this_week") => None,
        Some("last_week") => Some(tl_core::report::Period::LastWeek),
        Some("since_last") => Some(tl_core::report::Period::SinceLast),
        Some(other) => return Err(Fail::usage(format!("{other} isn't a period. Use this_week, last_week or since_last."))),
    };
    let v = s.call(Request::ReportGet { repo, period, all: Some(flag(args, "all")), from: text(args, "from").map(str::to_string), to: text(args, "to").map(str::to_string) })?;
    let report: tl_core::report::Report = parse(v.clone())?;
    let mut data = v;
    if let Some(o) = data.as_object_mut() {
        o.remove("markdown");
        o.remove("text");
    }
    Ok(Reply::new(report.markdown, data))
}

fn pr_checks(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    match text(args, "pr").map(str::trim).filter(|p| !p.is_empty()) {
        Some(pr) => {
            let v = s.call(Request::CiGet { repo, pr: pr.to_string() })?;
            let detail: tl_core::ci::CiDetail = parse(v.clone())?;
            Ok(Reply::new(show::ci(&detail), v))
        }
        None => {
            let v = s.call(Request::CiList { repo, refresh: Some(true) })?;
            let view: tl_core::ci::CiView = parse(v.clone())?;
            Ok(Reply::new(show::ci_list(&view), v))
        }
    }
}

fn tidy_suggestions(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let v = s.call(Request::TidyGet { repo })?;
    Ok(Reply::new(tidy_lines(&v), v))
}

fn ids(args: &Value, key: &str) -> Vec<String> {
    args[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn tidy(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let (accept, reject) = (ids(args, "accept"), ids(args, "reject"));
    if !accept.is_empty() || !reject.is_empty() {
        if !flag(args, "confirm") {
            return Err(Fail::new("needs_confirm", "Accepting or rejecting changes the map and docs for everyone.").with_fix("Ask the person, then call it again with confirm: true."));
        }
        let mut text = Vec::new();
        if !reject.is_empty() {
            s.call(Request::TidyReject { repo: repo.clone(), ids: reject.clone() })?;
            text.push(format!("Turned down {}.", reject.len()));
        }
        let mut data = Value::Null;
        if !accept.is_empty() {
            let accept = if accept == ["all"] {
                let v = s.call(Request::TidyGet { repo: repo.clone() })?;
                v["proposals"].as_array().into_iter().flatten().filter_map(|p| p["id"].as_str().map(str::to_string)).collect()
            } else {
                accept
            };
            data = s.call(Request::TidyAccept { repo: repo.clone(), ids: accept })?;
            text.push(format!("Applied {} and committed them; {} no longer fit.", data["applied"].as_u64().unwrap_or(0), data["skipped"].as_u64().unwrap_or(0)));
        }
        let v = s.call(Request::TidyGet { repo })?;
        text.push(tidy_lines(&v));
        return Ok(Reply::new(text.join("\n"), json!({ "accepted": data, "view": v })));
    }
    if !flag(args, "look") {
        return Err(Fail::usage("Pass look: true, accept or reject.").with_fix("tidy_suggestions lists what's waiting."));
    }
    let v = s.call(Request::TidyRun { repo })?;
    Ok(Reply::new("The agent is looking over the map and docs. Read tidy_suggestions in a minute; nothing changes until accepted.", v))
}

fn map_results(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    if let Some(screen) = text(args, "screen") {
        let runs = s.call(Request::MapRuns { repo, screen: screen.to_string(), feature: None })?;
        let mut list: Vec<Value> = runs.as_array().cloned().unwrap_or_default();
        list.sort_by(|a, b| b["started_ms"].as_i64().cmp(&a["started_ms"].as_i64()));
        list.truncate(number(args, "runs").unwrap_or(3) as usize);
        let compact: Vec<Value> = list
            .iter()
            .map(|r| {
                let steps: Vec<Value> = r["steps"].as_array().map(|a| a.iter().map(|st| json!({ "journey": st["journey"], "name": st["name"], "status": st["status"], "detail": clip(st["detail"].as_str().unwrap_or(""), 600), "screenshot": st["screenshot"] })).collect()).unwrap_or_default();
                let finished = !r["finished_ms"].is_null();
                json!({ "run": r["id"], "started_ms": r["started_ms"], "finished": finished, "exit_code": r["exit_code"], "target": r["target"], "steps": steps, "output_tail": if steps.is_empty() { json!(tail(r["output"].as_str().unwrap_or(""), 20)) } else { Value::Null } })
            })
            .collect();
        let mut text = if compact.is_empty() { format!("{screen} has no runs yet. Start one with run_map.") } else { String::new() };
        for r in &compact {
            let passed = r["exit_code"] == 0;
            text.push_str(&format!("Run {} · {}\n", r["run"].as_str().unwrap_or(""), if r["finished"] != true { "running" } else if passed { "passed" } else { "failed" }));
            for st in r["steps"].as_array().into_iter().flatten() {
                let shot = st["screenshot"].as_str().map(|n| format!(" [{n}]")).unwrap_or_default();
                let detail = st["detail"].as_str().filter(|d| !d.is_empty() && st["status"] == "fail").map(|d| format!(" — {d}")).unwrap_or_default();
                text.push_str(&format!("  {} {} · {}{detail}{shot}\n", st["status"].as_str().unwrap_or(""), st["journey"].as_str().unwrap_or(""), st["name"].as_str().unwrap_or("")));
            }
        }
        return Ok(Reply::new(text.trim_end().to_string(), json!({ "screen": screen, "runs": compact })));
    }
    let map = s.call(Request::MapGet { repo })?;
    if map["exists"] == false {
        return Ok(Reply::new("This repository has no feature map yet. Draft one in the app (Map).", json!({ "screens": [] })));
    }
    let names: Map<String, Value> = map.pointer("/map/areas").and_then(Value::as_array).into_iter().flatten().flat_map(|a| a["screens"].as_array().cloned().unwrap_or_default()).filter_map(|sc| Some((sc["id"].as_str()?.to_string(), sc["name"].clone()))).collect();
    let screens: Vec<Value> = map["screens"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|sc| {
            let id = sc["id"].as_str().unwrap_or("");
            json!({ "screen": id, "name": names.get(id), "health": sc["health"], "running": !sc["running"].is_null(), "out_of_date": sc["out_of_date"].as_array().is_some_and(|a| !a.is_empty()), "latest": sc["latest"].as_object().map(|l| json!({ "run": l["id"], "passed": l["passed"], "steps": l["steps"], "steps_passed": l["steps_passed"], "started_ms": l["started_ms"] })) })
        })
        .collect();
    let text = screens
        .iter()
        .map(|sc| {
            let latest = match &sc["latest"] {
                Value::Null => "never run".to_string(),
                l => format!("{} {}/{} steps", if l["passed"] == true { "passed" } else { "failed" }, l["steps_passed"], l["steps"]),
            };
            format!("{} · {}{}{}", sc["screen"].as_str().unwrap_or(""), latest, if sc["running"] == true { " · running" } else { "" }, if sc["out_of_date"] == true { " · out of date" } else { "" })
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Reply::new(if text.is_empty() { "The map has no screens.".into() } else { text }, json!({ "screens": screens })))
}

fn get_screenshot(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let run = need(args, "run")?.to_string();
    let name = need(args, "name")?.to_string();
    let repo = s.repo(args)?;
    let file = s.call(Request::MapRunFile { repo, run: run.clone(), name: name.clone() })?;
    let body = file.as_str().unwrap_or_default();
    if let Some((head, data)) = body.strip_prefix("data:").and_then(|b| b.split_once(";base64,"))
        && head.starts_with("image/")
    {
        let mut r = Reply::new(format!("{name} from run {run}"), json!({ "run": run, "name": name, "mime": head }));
        r.image = Some((head.to_string(), data.to_string()));
        return Ok(r);
    }
    Ok(Reply::new(clip(body, 60_000), json!({ "run": run, "name": name })))
}

fn get_ready_status(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let map = s.call(Request::MapGet { repo })?;
    let queue = map.get("queue").cloned().unwrap_or(Value::Null);
    let ready = queue.get("ready").cloned().unwrap_or(Value::Null);
    let mut text = if ready.is_null() { "Nothing is being prepared.".to_string() } else { ready_text(&ready) };
    if let Some(cur) = queue.get("current").filter(|c| !c.is_null()) {
        text.push_str(&format!("\nRunning now: {}", cur["screen"].as_str().unwrap_or("")));
    }
    let waiting = queue["waiting"].as_array().map(Vec::len).unwrap_or(0);
    if waiting > 0 {
        text.push_str(&format!("\n{waiting} runs waiting"));
    }
    if let Some(b) = queue.get("batch").filter(|b| !b.is_null()) {
        let items = b["items"].as_array().cloned().unwrap_or_default();
        let done = items.iter().filter(|i| !i["outcome"].is_null()).count();
        text.push_str(&format!("\nRun all: {done} of {} screens done{}", items.len(), if b["finished_ms"].is_null() { "" } else { " (finished)" }));
    }
    Ok(Reply::new(text, json!({ "ready": ready, "current": queue["current"], "waiting": waiting, "batch": queue["batch"] })))
}

fn ship(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let method = match text(args, "method").unwrap_or("pull_request") {
        "pull_request" | "pr" => tl_core::ShipMethod::PullRequest,
        "merge" => tl_core::ShipMethod::Merge,
        other => return Err(Fail::usage(format!("method takes pull_request or merge, not {other}."))),
    };
    let options: tl_core::ShipOptions = parse(s.call(Request::ShipOptions { repo: repo.clone(), id: id.clone() })?)?;
    let blocked = match method {
        tl_core::ShipMethod::Merge => options.merge_blocked,
        tl_core::ShipMethod::PullRequest => options.pull_request_blocked,
    };
    if let Some(why) = blocked {
        return Err(Fail::new("blocked", why));
    }
    let f: FeatureView = parse(s.call(Request::ShipRun { repo, id: id.clone(), method, text: None, draft: Some(flag(args, "draft")), allow_rules: None })?)?;
    let text = match f.shipped.as_ref() {
        Some(x) => format!("{id} shipped to {}{}", x.target, x.url.as_deref().map(|u| format!(" · {u}")).unwrap_or_default()),
        None => format!("{id} shipped."),
    };
    Ok(Reply::new(text, json!({ "id": id, "shipped": f.shipped })))
}

fn merge_pr(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let method = serde_json::from_value(json!(text(args, "style").unwrap_or("squash"))).map_err(|_| Fail::usage("style takes squash, merge or rebase."))?;
    let auto = flag(args, "auto");
    let v = s.call(Request::PrMerge { repo, id: id.clone(), method, auto })?;
    Ok(Reply::new(if auto { format!("{id} merges once its checks pass.") } else { format!("Merged {id}'s pull request.") }, json!({ "id": id, "result": v })))
}

fn attempts_reply(v: Value, head: Option<String>) -> Result<Reply, Fail> {
    let view: tl_core::attempts::AttemptsView = parse(v.clone())?;
    let body = crate::attempts::view_text(&view);
    Ok(Reply::new(match head { Some(h) => format!("{h}\n{body}"), None => body }, v))
}

fn best_of_n(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let attempts = match args.get("attempts").and_then(Value::as_array) {
        Some(list) => list
            .iter()
            .map(|a| {
                let agent = a.get("agent").and_then(Value::as_str).map(place::agent).transpose().map_err(Fail::usage)?;
                let model = a.get("model").and_then(Value::as_str).map(str::to_string).filter(|m| !m.trim().is_empty());
                Ok(tl_core::attempts::AttemptAgent { agent, model })
            })
            .collect::<Result<Vec<_>, Fail>>()?,
        None => crate::attempts::parse_agents("claude,codex").map_err(Fail::usage)?,
    };
    let task = text(args, "task").map(str::to_string);
    let repo = s.repo(args)?;
    let v = s.call(Request::AttemptsStart { repo, id: id.clone(), attempts, task })?;
    attempts_reply(v, Some(format!("Started attempts for {id}. wait_for their ids, then compare_attempts or pick_attempt.")))
}

fn get_attempts(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let v = s.call(Request::AttemptsGet { repo, id })?;
    attempts_reply(v, None)
}

fn compare_attempts(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let agent = agent(args)?;
    let repo = s.repo(args)?;
    let v = s.call(Request::AttemptsCompare { repo, id, agent })?;
    attempts_reply(v, Some("Comparing. get_attempts shows the recommendation when it's done.".into()))
}

fn pick_attempt(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let winner = match text(args, "winner") {
        Some(w) => Some(place::feature_id(w).ok_or_else(|| Fail::usage(format!("{w} isn't a feature id. Use one like FEAT-5.")))?),
        None if flag(args, "drop_all") => None,
        None => return Err(Fail::usage("Pass winner, or drop_all: true.")),
    };
    let keep = ids(args, "keep").iter().map(|k| place::feature_id(k).ok_or_else(|| Fail::usage(format!("{k} isn't a feature id.")))).collect::<Result<Vec<_>, Fail>>()?;
    let repo = s.repo(args)?;
    let v = s.call(Request::AttemptsPick { repo, id: id.clone(), winner: winner.clone(), keep: Some(keep) })?;
    let head = match winner {
        Some(w) => format!("{id} now has {w}'s changes; the other attempts' folders are being removed."),
        None => format!("Dropped the attempts for {id}."),
    };
    attempts_reply(v, Some(head))
}

fn hand_off(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let agent = agent(args)?;
    let repo = s.repo(args)?;
    let Some(note) = text(args, "note").map(str::to_string) else {
        let v = s.call(Request::HandoffDraft { repo, id: id.clone(), agent })?;
        let draft: tl_core::handoff::HandoffDraft = parse(v.clone())?;
        return Ok(Reply::new(format!("Drafted the handoff note for {id} (nothing sent). Show it to the person, edit it if needed, then call hand_off again with note.\n\n{}", draft.note), v));
    };
    let keep_running = flag(args, "keep_running");
    let f: FeatureView = parse(s.call(Request::HandoffSend { repo, id: id.clone(), note, agent, stop: Some(!keep_running), model: None })?)?;
    let head = if keep_running && f.last_run.as_ref().is_some_and(|r| r.running) {
        format!("The note goes out when {id}'s current turn ends.")
    } else {
        format!("Handed {id} off · {}", show::agent_line(&f))
    };
    Ok(feature_reply(&f, head))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_named_once_and_described() {
        let mut names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
        for t in TOOLS {
            let schema = (t.schema)();
            for r in schema["required"].as_array().into_iter().flatten() {
                assert!(schema["properties"].get(r.as_str().unwrap_or("")).is_some(), "{} requires an unknown {r}", t.name);
            }
        }
        assert!(TOOLS.iter().filter(|t| t.destructive).all(|t| (t.schema)()["required"].as_array().is_some_and(|r| r.contains(&json!("confirm")))));
    }

    #[test]
    fn thread_entries_are_compact() {
        let e = json!({ "seq": 3, "at_ms": 1, "feature_id": "FEAT-1", "v": 1, "kind": { "type": "agent_text", "run_id": "r", "text": "Done." } });
        let c = entry(&e).expect("kept");
        assert_eq!(c["type"], "agent_text");
        assert_eq!(c["text"], "Done.");
        assert!(c.get("run_id").is_none());
        assert_eq!(line(&c), "Agent: Done.");
        assert!(entry(&json!({ "seq": 4, "kind": { "type": "agent_usage" } })).is_none());
    }
}
