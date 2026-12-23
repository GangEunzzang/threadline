import type { Event, EventKind, FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { chatRows, needOf, toneOf, runEndOf } from "./model";
import { href, parse } from "./route";

let seq = 0;
const ev = (kind: EventKind): Event => ({ seq: ++seq, feature_id: "FEAT-1", at_ms: seq, v: 1, kind });

function feature(over: Partial<FeatureView> = {}): FeatureView {
  return {
    id: "FEAT-1",
    title: "Coupons",
    spec: "",
    spec_approved: true,
    stages: [],
    group: "in_progress",
    status_line: "",
    last_run: null,
    paused: null,
    files: [],
    build_started: false,
    design_to_build: false,
    worktree_kept: false,
    issue: null,
    criteria: [],
    questions: [],
    queued: [],
    context: null,
    reviewing: false,
    progress: null,
    design: null,
    checks: null,
    screen_checks: [],
    qa_verified: false,
    shipped: null,
    session: { point: null, rewinds: [], forks: [], adopted: null } as unknown as FeatureView["session"],
    branch_from: null,
    asked: null,
    accounts: [],
    created_ms: 0,
    updated_ms: 0,
    ...over,
  } as unknown as FeatureView;
}

describe("needs", () => {
  it("puts open spec questions first, with their options", () => {
    const f = feature({ spec_approved: false, questions: [{ id: "q1", question: "Keep the code?", options: ["Keep it", "Clear it"], answer: null }], asked: { kind: "question", text: "?", at_ms: 0 } });
    expect(needOf(f)).toEqual({ kind: "questions", questions: f.questions });
    expect(toneOf(f)).toBe("you");
  });

  it("reads failures and running agents", () => {
    expect(needOf(feature({ stages: [{ id: "build", status: "failed", note: "", say: { code: "build_failed", vars: {} } }] }))).toEqual({ kind: "failed", stage: "build" });
    expect(toneOf(feature({ stages: [{ id: "build", status: "failed", note: "", say: { code: "build_failed", vars: {} } }] }))).toBe("bad");
    const stopped = feature({ stages: [{ id: "build", status: "needs_you", note: "", say: { code: "build_stopped", vars: {} } }] });
    expect([needOf(stopped)?.kind, toneOf(stopped)]).toEqual(["decide", "you"]);
    expect([runEndOf({ ok: false }), runEndOf({ ok: false, end: "stopped" }), runEndOf({ ok: true })]).toEqual(["unknown", "stopped", "finished"]);
    const running = feature({ last_run: { run_id: "r", agent: "codex", running: true, purpose: "build", session_id: null, branch: "", worktree: "", base: "", account: null, model: null } as unknown as FeatureView["last_run"] });
    expect(toneOf(running)).toBe("working");
    expect(toneOf(feature({ group: "shipped" }))).toBe("ok");
    expect(needOf(feature())).toBeNull();
  });
});

describe("chat", () => {
  it("joins a run's text, tools and files into one reply", () => {
    const rows = chatRows([
      ev({ type: "message_sent", text: "Show the count" }),
      ev({ type: "run_started", run_id: "r1", agent: "codex", branch: "b", worktree: "w", base: "main", purpose: "build" }),
      ev({ type: "agent_tool", run_id: "r1", tool: "Edit", target: "AlertBanner.tsx" }),
      ev({ type: "agent_text", run_id: "r1", text: "Added the count." }),
      ev({ type: "files_changed", run_id: "r1", files: [{ path: "src/AlertBanner.tsx", added: 14, removed: 3 }] }),
      ev({ type: "run_finished", run_id: "r1", ok: true, summary: null, duration_ms: 61_000, cost_usd: 0.12 }),
    ]);
    expect(rows.map((r) => r.kind)).toEqual(["you", "agent", "end"]);
    const reply = rows[1];
    expect(reply?.kind === "agent" && reply.agent).toBe("codex");
    expect(reply?.kind === "agent" && reply.steps).toBe(1);
    expect(reply?.kind === "agent" && reply.files[0]?.added).toBe(14);
  });

  it("marks a refused command as allowed once it is", () => {
    const rows = chatRows([
      ev({ type: "tool_refused", run_id: "r1", tool: "Bash", target: "npm install date-fns", rule: "Bash(npm install:*)" }),
      ev({ type: "tool_refused", run_id: "r1", tool: "Bash", target: "npm install date-fns", rule: "Bash(npm install:*)" }),
    ]);
    expect(rows.filter((r) => r.kind === "refused")).toHaveLength(1);
    const after = chatRows([ev({ type: "tool_refused", run_id: "r1", tool: "Bash", target: "x", rule: "Bash(x)" }), ev({ type: "tool_allowed", rule: "Bash(x)", always: true })]);
    expect(after[0]?.kind === "refused" && after[0].allowed).toBe("always");
  });

  it("starts over after the chat is cleared", () => {
    const rows = chatRows([ev({ type: "message_sent", text: "old" }), ev({ type: "session_cleared" }), ev({ type: "message_sent", text: "new" })]);
    expect(rows.map((r) => (r.kind === "you" ? r.text : r.kind))).toEqual(["note", "new"]);
  });
});

describe("routes", () => {
  it("round-trips feature links with odd repository paths", () => {
    const r = { name: "feature" as const, repo: "/Users/me/my shop", id: "FEAT-3", view: "checks" as const };
    expect(parse(href(r))).toEqual(r);
    expect(parse("#/f/%2Fr/FEAT-1")).toEqual({ name: "feature", repo: "/r", id: "FEAT-1", view: "chat" });
    expect(parse("#/inbox")).toEqual({ name: "tab", tab: "inbox" });
    expect(parse("")).toEqual({ name: "tab", tab: "features" });
  });
});
