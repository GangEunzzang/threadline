import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { buildTimeline, type AgentItem } from "./timeline";

useLang.getState().setPref("en");

let seq = 0;
const ev = (kind: EventKind): Event => ({ seq: ++seq, feature_id: "FEAT-1", at_ms: seq * 1000, v: 1, kind });

describe("buildTimeline", () => {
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
      { kind: "system", key: "s2", text: "Checks failed · npm test", tone: "bad" },
      { kind: "system", key: "s3", text: "Merged into main as abcdef1.", tone: "ok" },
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
});
