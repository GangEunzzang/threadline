import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { buildTimeline } from "./timeline";

let seq = 0;
const ev = (kind: EventKind): Event => ({ seq: ++seq, feature_id: "FEAT-1", at_ms: seq * 1000, v: 1, kind });

describe("buildTimeline", () => {
  it("groups consecutive tool calls into one steps block inside the run", () => {
    const run_id = "FEAT-1-run-3";
    const items = buildTimeline([
      ev({ type: "feature_created", title: "t", description: "d" }),
      ev({ type: "message_sent", text: "go" }),
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c" }),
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
