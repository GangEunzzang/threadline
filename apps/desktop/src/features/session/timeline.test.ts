import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { buildTimeline, designEdits, EDITS_PREFIX, latestTasks, saysLimitHit, saysSignedOut, serverOf, tokenCount, toolLabel, type AgentItem } from "./timeline";

useLang.getState().setPref("en");

let seq = 0;
const ev = (kind: EventKind): Event => ({ seq: ++seq, feature_id: "FEAT-1", at_ms: seq * 1000, v: 1, kind });

describe("buildTimeline", () => {
  it("says once that there is no design step when design is skipped right after approval", () => {
    const texts = (events: Event[]) => buildTimeline(events).map((i) => (i.kind === "system" ? i.text : i.kind));
    expect(texts([ev({ type: "spec_approved" }), ev({ type: "design_skipped" })])).toEqual(["Spec approved. No design step for this one. Tell the agent what to build."]);
    expect(texts([ev({ type: "spec_approved" }), ev({ type: "message_sent", text: "later" }), ev({ type: "design_skipped" })])).toEqual([
      "Spec approved. Draft designs on the Design tab, or tell the agent what to build.",
      "user",
      "Design skipped.",
    ]);
  });

  it("groups consecutive tool calls into one steps block inside the run", () => {
    const run_id = "FEAT-1-run-3";
    const items = buildTimeline([
      ev({ type: "feature_created", title: "t", description: "d" }),
      ev({ type: "message_sent", text: "go" }),
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "agent_tool", run_id, tool: "Read", target: "a.rs" }),
      ev({ type: "agent_tool", run_id, tool: "Edit", target: "a.rs" }),
      ev({ type: "agent_text", run_id, text: "Done" }),
      ev({ type: "files_changed", run_id, files: [{ path: "a.rs", added: 2, removed: 0 }] }),
      ev({ type: "run_finished", run_id, ok: true, summary: "Done", duration_ms: 4000, cost_usd: 0.01 }),
    ]);
    expect(items.map((i) => i.kind)).toEqual(["system", "user", "agent"]);
    const agent = items[2];
    if (agent?.kind !== "agent") throw new Error("expected agent item");
    expect(agent.blocks).toEqual([
      { type: "steps", steps: [{ tool: "Read", target: "a.rs" }, { tool: "Edit", target: "a.rs" }] },
      { type: "text", text: "Done" },
    ]);
    expect(agent.files).toHaveLength(1);
    expect(agent.finished?.ok).toBe(true);
  });

  it("keeps a reply's files as the run left them, not the person's later edits", () => {
    const run_id = "FEAT-1-run-4";
    const items = buildTimeline([
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "files_changed", run_id, files: [{ path: "a.rs", added: 2, removed: 0 }] }),
      ev({ type: "run_finished", run_id, ok: true, summary: "Done", duration_ms: 4000, cost_usd: null }),
      ev({ type: "files_changed", run_id, files: [{ path: "a.rs", added: 2, removed: 0 }, { path: "notes.md", added: 0, removed: 0 }] }),
    ]);
    expect((items[0] as AgentItem).files.map((f) => f.path)).toEqual(["a.rs"]);
  });

  it("folds the design editor's hand-edits message into a note", () => {
    const text = `${EDITS_PREFIX}B (B · Calendar)\n\nI changed this option by hand.\n\n1. Button text “Pay” → “Pay now”\n   - Element: \`a.btn\`\n\n2. Card padding 16px → 24px\n   - Element: \`aside.card\``;
    expect(designEdits(text)).toEqual({ option: "B", count: 2 });
    expect(designEdits("Make option B calmer")).toBeUndefined();
    const items = buildTimeline([ev({ type: "message_sent", text }), ev({ type: "message_sent", text: "Thanks" })]);
    expect(items.map((i) => (i.kind === "user" ? i.edits : null))).toEqual([{ option: "B", count: 2 }, undefined]);
  });

  it("tells a plan-limit message from other failures", () => {
    expect(saysLimitHit("Claude AI usage limit reached|1797000000")).toBe(true);
    expect(saysLimitHit("You've hit your limit · resets 3pm")).toBe(true);
    expect(saysSignedOut("Not logged in · Please run /login")).toBe(true);
    expect(saysSignedOut("Invalid API key · Please run /login")).toBe(true);
    expect(saysSignedOut("Built the cart count.")).toBe(false);
    expect(saysLimitHit("Tests failed: 3 of 10")).toBe(false);
  });

  it("adds up the tokens a run reports", () => {
    const run_id = "FEAT-1-run-5";
    const items = buildTimeline([
      ev({ type: "run_started", run_id, agent: "codex", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "agent_text", run_id, text: "Done" }),
      ev({ type: "agent_usage", run_id, input_tokens: 145098, cached_input_tokens: 112000, output_tokens: 335 }),
      ev({ type: "run_finished", run_id, ok: true, summary: "Done", duration_ms: 4000, cost_usd: null }),
    ]);
    const agent = items[0] as AgentItem;
    expect(agent.tokens).toBe(145433);
    expect(tokenCount(agent.tokens ?? 0)).toBe("145k");
    expect(tokenCount(1250)).toBe("1.3k");
    expect(tokenCount(950)).toBe("950");
    expect(tokenCount(2_400_000)).toBe("2.4M");
  });

  it("splits a run around a message sent while it works, and keeps its suggestions", () => {
    const run_id = "FEAT-1-run-9";
    const items = buildTimeline([
      ev({ type: "message_sent", text: "go" }),
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "agent_text", run_id, text: "Starting" }),
      ev({ type: "message_sent", text: "Use a dropdown" }),
      ev({ type: "agent_text", run_id, text: "Switched to a dropdown" }),
      ev({ type: "spec_suggestions", run_id, items: [{ kind: "criterion", text: "Shows a dropdown" }] }),
      ev({ type: "run_finished", run_id, ok: true, summary: null, duration_ms: 1000, cost_usd: null }),
      ev({ type: "message_queued", text: "later", attachments: [], allow_commands: true, target: null, model: null }),
    ]);
    expect(items.map((i) => i.kind)).toEqual(["user", "agent", "user", "agent"]);
    const [, first, , second] = items as [unknown, AgentItem, unknown, AgentItem];
    expect(first.continued).toBe(true);
    expect(first.finished).toBeNull();
    expect(second.blocks).toEqual([{ type: "text", text: "Switched to a dropdown" }]);
    expect(second.finished?.ok).toBe(true);
    expect(second.suggestions).toEqual([{ kind: "criterion", text: "Shows a dropdown" }]);
  });

  it("ignores agent output for unknown runs", () => {
    const items = buildTimeline([ev({ type: "agent_text", run_id: "nope", text: "x" })]);
    expect(items).toEqual([]);
  });
});

describe("buildTimeline · QA and ship", () => {
  it("shows check results and shipping as system lines", () => {
    const at = (seq: number, kind: Event["kind"]): Event => ({ seq, feature_id: "FEAT-1", at_ms: seq, v: 1, kind });
    const items = buildTimeline([
      at(1, { type: "checks_started", command: "npm test" }),
      at(2, { type: "checks_finished", command: "npm test", ok: false, output: "1 failed", duration_ms: 900 }),
      at(3, { type: "shipped", method: "merge", commit: "abcdef1234", target: "main", url: null }),
    ]);
    expect(items).toEqual([
      { kind: "system", key: "s2", seq: 2, text: "Checks failed · npm test", tone: "bad" },
      { kind: "system", key: "s3", seq: 3, text: "Merged into main as abcdef1.", tone: "ok" },
    ]);
  });

  it("tells when a stacked feature moves onto main, without a second 'opened' line", () => {
    const at = (seq: number, kind: Event["kind"]): Event => ({ seq, feature_id: "FEAT-2", at_ms: seq, v: 1, kind });
    const pr = (seq: number, target: string) => at(seq, { type: "shipped", method: "pull_request", commit: "c", target, url: "https://github.com/o/r/pull/2" });
    const items = buildTimeline([
      at(1, { type: "stacked_on", parent: "FEAT-1", branch: "thread/feat-1" }),
      pr(2, "thread/feat-1"),
      at(3, { type: "restacked", onto: "main" }),
      at(4, { type: "branch_updated", from: "main", commit: "t" }),
      pr(5, "main"),
      at(6, { type: "spec_approved" }),
      pr(7, "main"),
    ]).map((i) => (i.kind === "system" ? i.text : i.kind));
    expect(items).toEqual([
      "Builds on FEAT-1, starting from its branch.",
      "Pull request opened against thread/feat-1.",
      "FEAT-1 landed. Moved onto main; the pull request goes there now.",
      "Brought in the latest main.",
      expect.stringContaining("Spec approved"),
      "Pull request opened against main.",
    ]);
  });
});

describe("plans", () => {
  it("keeps one plan per run and updates it", () => {
    const run = { run_id: "r1", agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" };
    const items = buildTimeline([
      { seq: 1, at_ms: 1, feature_id: "FEAT-1", kind: { type: "run_started", ...run } },
      { seq: 2, at_ms: 2, feature_id: "FEAT-1", kind: { type: "agent_tool", run_id: "r1", tool: "TodoWrite", target: "[~] Add button\n[ ] Test" } },
      { seq: 3, at_ms: 3, feature_id: "FEAT-1", kind: { type: "agent_tool", run_id: "r1", tool: "Edit", target: "a.js" } },
      { seq: 4, at_ms: 4, feature_id: "FEAT-1", kind: { type: "agent_tool", run_id: "r1", tool: "TodoWrite", target: "[x] Add button\n[~] Test" } },
    ] as unknown as Event[]);
    const agent = items[0] as AgentItem;
    const plans = agent.blocks.filter((b) => b.type === "plan");
    expect(plans).toHaveLength(1);
    expect(plans[0]).toEqual({ type: "plan", items: [{ state: "done", text: "Add button" }, { state: "doing", text: "Test" }] });
  });

  it("tells about option revisions and pins in plain lines", () => {
    const pin = (id: string, by: "agent" | "person") => ev({ type: "pin_added", pin: { id, round: 1, key: "B", x: 1, y: 2, text: "t", by } });
    const items = buildTimeline([
      ev({ type: "design_revision_requested", round: 1, key: "B", revision: 2, brief: "sticky" }),
      pin("pin-1", "agent"),
      pin("pin-2", "agent"),
      pin("pin-3", "person"),
      ev({ type: "design_revised", round: 1, key: "B", revision: 2, variant: { key: "B", title: "B", path: "p", covers: [], route: null, files: [] } }),
      ev({ type: "design_revised", round: 1, key: "B", revision: 3, variant: null }),
      ev({ type: "pins_sent", ids: ["pin-3"] }),
    ]);
    expect(items.map((i) => (i.kind === "system" ? i.text : i.kind))).toEqual([
      "Revising option B · v2",
      "The agent left 2 pins on the designs.",
      "Option B v2 is ready. The earlier version is kept.",
      "Option B didn’t change this time.",
      "1 pin sent to the agent.",
    ]);
  });

  it("keeps one line per screen check, moved to the latest result with a run count", () => {
    const screen = (passed: boolean, name = "Cart") =>
      ev({ type: "screen_run_finished", run: `r${seq}`, screen: name.toLowerCase(), name, passed, steps: 3, steps_passed: passed ? 3 : 2, auto: false });
    const items = buildTimeline([
      ev({ type: "feature_created", title: "t", description: "d" }),
      screen(false),
      screen(false, "Home"),
      ev({ type: "message_sent", text: "fix it" }),
      screen(false),
      screen(true),
    ]);
    const lines = items.flatMap((i) => (i.kind === "system" ? [i.text] : i.kind === "user" ? [`> ${i.text}`] : []));
    expect(lines).toEqual([
      "Feature created. Edit the spec on the right, then approve it.",
      "Screen check failed · Home · 2 of 3 steps",
      "> fix it",
      "Screen check passed · Cart · 3 of 3 steps · run 3 times",
    ]);
  });
  it("says why a run paused at the plan limit and when it goes on", () => {
    const run_id = "FEAT-1-run-9";
    const at = new Date(2026, 11, 9, 14, 20).getTime();
    const items = buildTimeline([
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "run_finished", run_id, ok: false, summary: "You've hit your limit", duration_ms: 1, cost_usd: null }),
      ev({ type: "run_paused", run_id, resets_ms: at, resumes: true }),
      ev({ type: "pause_ended", run_id, resumed: true }),
      ev({ type: "run_paused", run_id, resets_ms: null, resumes: false }),
    ]);
    const lines = items.flatMap((i) => (i.kind === "system" ? [i.text] : []));
    expect(lines[0]).toMatch(/^Hit the rate limit, resumes (14:20|\w{3} 14:20|.+ 14:20)$/);
    expect(lines.slice(1)).toEqual(["The limit reset. Going on.", "Hit the rate limit"]);
  });

  it("notes when a run went on with another account", () => {
    const back = new Date(2026, 11, 9, 14, 20).getTime();
    const items = buildTimeline([
      ev({ type: "account_switched", agent: "codex", from: "system", to: "a1", from_label: "you@personal.dev", to_label: "dev@example.com", back_ms: back }),
      ev({ type: "account_switched", agent: "claude_code", from: "system", to: "a2", from_label: "Claude Code", to_label: "Claude Code 2", back_ms: null }),
      ev({ type: "account_picked", agent: "codex", account: "a1" }),
      ev({ type: "run_account", run_id: "FEAT-1-run-3", account: "a1" }),
    ]);
    const lines = items.flatMap((i) => (i.kind === "system" ? [i.text] : []));
    expect(lines[0]).toMatch(/^Switched Codex to dev@example\.com — you@personal\.dev hit its limit\. Back to it after .*14:20\.$/);
    expect(lines.slice(1)).toEqual(["Switched Claude Code to Claude Code 2 — Claude Code hit its limit."]);
  });

  it("keeps refused tools on their run until they're allowed", () => {
    const run_id = "FEAT-1-run-20";
    const events = [
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "tool_refused", run_id, tool: "mcp__pencil__get_guidelines", target: "", rule: "mcp__pencil__get_guidelines" }),
      ev({ type: "tool_refused", run_id, tool: "Bash", target: "curl -s x.dev", rule: "Bash(curl:*)" }),
      ev({ type: "run_finished", run_id, ok: true, summary: "Couldn't", duration_ms: 1, cost_usd: null }),
    ];
    const before = buildTimeline(events)[0] as AgentItem;
    expect(before.refused.map((r) => [r.rule, r.allowed])).toEqual([
      ["mcp__pencil__get_guidelines", null],
      ["Bash(curl:*)", null],
    ]);
    const after = buildTimeline([...events, ev({ type: "tool_allowed", rule: "Bash(curl:*)", always: true })])[0] as AgentItem;
    expect(after.refused.map((r) => r.allowed)).toEqual([null, "always"]);
    expect(toolLabel("mcp__pencil__get_guidelines")).toBe("pencil · get_guidelines");
    expect(toolLabel("WebFetch")).toBe("WebFetch");
    const server = buildTimeline([...events, ev({ type: "tool_allowed", rule: "mcp__pencil__*", always: true })])[0] as AgentItem;
    expect(server.refused.map((r) => r.allowed)).toEqual(["always", null]);
    expect(serverOf("mcp__claude_ai_Figma__get_code")).toEqual({ name: "claude_ai_Figma", rule: "mcp__claude_ai_Figma__*" });
    expect(serverOf("Bash")).toBeNull();
  });
});

describe("rewind, compact and helpers", () => {
  const run = (n: number) => ({ run_id: `FEAT-1-run-${n}`, agent: "claude_code", branch: "b", worktree: "w", base: "c" });
  const at = (s: number, kind: EventKind): Event => ({ seq: s, feature_id: "FEAT-1", at_ms: s * 1000, v: 1, kind });

  it("folds rewound messages under the rewind, and brings them back when it is undone", () => {
    const events = [
      at(1, { type: "message_sent", text: "a" }),
      at(2, { type: "run_started", ...run(1), purpose: "build" }),
      at(3, { type: "run_finished", run_id: run(1).run_id, ok: true, summary: null, duration_ms: 1, cost_usd: null }),
      at(4, { type: "message_sent", text: "also b" }),
      at(5, { type: "run_started", ...run(4), purpose: "build" }),
      at(6, { type: "run_finished", run_id: run(4).run_id, ok: true, summary: null, duration_ms: 1, cost_usd: null }),
      at(7, { type: "rewound", seq: 4, chat: true, files: true, session: null, before: null, undo: "u" }),
    ];
    const items = buildTimeline(events);
    expect(items.map((i) => i.kind)).toEqual(["user", "agent", "rewound"]);
    const rewound = items[2];
    if (rewound?.kind !== "rewound") throw new Error("expected rewind");
    expect(rewound.to).toBe("also b");
    expect(rewound.hidden.map((i) => i.kind)).toEqual(["user", "agent"]);
    const undone = buildTimeline([...events, at(8, { type: "rewind_undone", rewind: 7 })]);
    expect(undone.map((i) => i.kind)).toEqual(["user", "agent", "user", "agent"]);
  });

  it("folds the chat before a compaction behind the compaction card", () => {
    const items = buildTimeline([
      at(1, { type: "message_sent", text: "a" }),
      at(2, { type: "run_started", ...run(1), purpose: "build" }),
      at(3, { type: "run_finished", run_id: run(1).run_id, ok: true, summary: null, duration_ms: 1, cost_usd: null }),
      at(4, { type: "message_sent", text: "/compact" }),
      at(5, { type: "run_started", ...run(4), purpose: "compact" }),
      at(6, { type: "compacted", run_id: run(4).run_id, before_tokens: 142000, after_tokens: 18000, summary: "Coupons stack." }),
      at(7, { type: "run_finished", run_id: run(4).run_id, ok: true, summary: null, duration_ms: 1, cost_usd: null }),
      at(8, { type: "message_sent", text: "next" }),
    ]);
    expect(items.map((i) => i.kind)).toEqual(["compact", "user"]);
    const card = items[0];
    if (card?.kind !== "compact") throw new Error("expected card");
    expect([card.before, card.after, card.summary, card.command]).toEqual([142000, 18000, "Coupons stack.", "/compact"]);
    expect(card.earlier.map((i) => i.kind)).toEqual(["user", "agent", "user"]);
  });

  it("keeps helpers on their run, and ends the ones still open when the run ends", () => {
    const r = run(1).run_id;
    const items = buildTimeline([
      at(1, { type: "message_sent", text: "a" }),
      at(2, { type: "run_started", ...run(1), purpose: "build" }),
      at(3, { type: "task_started", run_id: r, task: "t1", handle: "h1", kind: "agent", name: "Explore", description: "Find sums", prompt: "Find" }),
      at(4, { type: "task_started", run_id: r, task: "t2", handle: "h2", kind: "shell", name: "", description: "npm run dev", prompt: "" }),
      at(5, { type: "task_step", run_id: r, task: "t1", tool: "Read", target: "cart.py" }),
      at(6, { type: "task_finished", run_id: r, task: "t1", status: "done", summary: "14 files", duration_ms: 38000 }),
      at(7, { type: "run_finished", run_id: r, ok: true, summary: null, duration_ms: 1, cost_usd: null }),
    ]);
    const helpers = latestTasks(items);
    expect(helpers?.tasks.map((t) => [t.id, t.state, t.steps.length])).toEqual([
      ["t1", "done", 1],
      ["t2", "stopped", 0],
    ]);
    expect(helpers?.running).toBe(false);
  });
});

describe("a chat that reads cleanly", () => {
  const run = (n: number, files: { path: string; added: number; removed: number }[]): Event[] => {
    const run_id = `FEAT-1-run-${n}`;
    return [
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "files_changed", run_id, files }),
      ev({ type: "run_finished", run_id, ok: true, summary: "Done", duration_ms: 4000, cost_usd: 0.01 }),
    ];
  };

  it("marks a message Threadline sent for the person as a note, not as their own words", () => {
    const items = buildTimeline([ev({ type: "message_sent", text: "Draft the spec from my request." }), ev({ type: "message_sent", text: "Add the banner" })]);
    expect(items.map((i) => (i.kind === "user" ? (i.note?.label ?? null) : i.kind))).toEqual(["Asked the agent to draft the spec", null]);
  });

  it("lists in a turn only the files whose numbers moved since the turn before", () => {
    const a = { path: "a.py", added: 2, removed: 0 };
    const b = { path: "b.py", added: 1, removed: 1 };
    const items = buildTimeline([...run(1, [a, b]), ...run(2, [a, b]), ...run(3, [a, { ...b, added: 5 }])]).filter((i): i is AgentItem => i.kind === "agent");
    expect(items.map((i) => i.changed.map((f) => f.path))).toEqual([["a.py", "b.py"], [], ["b.py"]]);
    expect(items[1]?.files).toHaveLength(2);
  });

  it("keeps why a run ended, and reads an event without a reason as unknown", () => {
    const run = (n: number, end?: "stopped" | "failed") => [
      ev({ type: "run_started", run_id: `FEAT-1-run-${n}`, agent: "claude_code", branch: "b", worktree: "/w", base: "c", purpose: "build" } as EventKind),
      ev({ type: "run_finished", run_id: `FEAT-1-run-${n}`, ok: false, summary: null, duration_ms: 1, cost_usd: null, ...(end ? { end } : {}) } as EventKind),
    ];
    const items = buildTimeline([...run(1, "stopped"), ...run(2, "failed"), ...run(3)]);
    expect(items.flatMap((i) => (i.kind === "agent" ? [i.finished?.end] : []))).toEqual(["stopped", "failed", "unknown"]);
  });

  it("says a repeated system line once, with how many times", () => {
    const failed = (): Event => ev({ type: "checks_finished", ok: false, command: "npm test", output: "", duration_ms: 10 } as EventKind);
    const items = buildTimeline([failed(), failed(), ev({ type: "message_sent", text: "again" }), failed()]);
    expect(items.map((i) => (i.kind === "system" ? (i.times ?? 1) : i.kind))).toEqual([2, "user", 1]);
  });

  it("says a system line once when only another system line sits between", () => {
    const failed = (): Event => ev({ type: "checks_finished", ok: false, command: "npm test", output: "", duration_ms: 10 } as EventKind);
    const items = buildTimeline([failed(), ev({ type: "feature_created" } as EventKind), failed()]);
    expect(items.filter((i) => i.kind === "system").map((i) => (i.kind === "system" ? (i.times ?? 1) : 0))).toEqual([2, 1]);
  });

  it("says a message Threadline sent twice in a row once", () => {
    const draft = (): Event => ev({ type: "message_sent", text: "Draft the spec from my request." });
    const items = buildTimeline([draft(), draft(), ev({ type: "message_sent", text: "again" }), ev({ type: "message_sent", text: "again" })]);
    expect(items.map((i) => (i.kind === "user" ? (i.times ?? 1) : i.kind))).toEqual([2, 1, 1]);
  });

  it("repeats the done-when count only when it changes", () => {
    const report = (status: "done" | "todo"): Event => ev({ type: "criteria_report", purpose: "build", items: [{ id: "", criterion: "x", status, note: "" }] });
    const lines = buildTimeline([report("todo"), ev({ type: "message_sent", text: "go" }), report("todo"), ev({ type: "message_sent", text: "go" }), report("done")]).filter((i) => i.kind === "system");
    expect(lines.map((i) => (i.kind === "system" ? i.text : ""))).toEqual(["0 of 1 done-when items met", "1 of 1 done-when items met"]);
  });
});
