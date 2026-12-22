import { describe, expect, it } from "vitest";
import type { AgentHooks, TermAgentStatus } from "@threadline/api-client";
import { callsYou, missingHooks, untrustedHooks, mostUrgent, ofFeature, replace, rollUp } from "./model";

const s = (pane: string, state: TermAgentStatus["state"], extra: Partial<TermAgentStatus> = {}): TermAgentStatus => ({
  pane,
  repo: "/r",
  feature: "FEAT-1",
  agent: "claude_code",
  state,
  at_ms: 1,
  ...extra,
});

describe("terminal agents", () => {
  it("replaces one pane and drops it when it leaves", () => {
    const list = replace([s("a", "working"), s("b", "done")], "a", s("a", "waiting"));
    expect(list.map((x) => [x.pane, x.state])).toEqual([["a", "waiting"], ["b", "done"]]);
    expect(replace(list, "a", null).map((x) => x.pane)).toEqual(["b"]);
  });

  it("calls you when it finishes or starts waiting, not while it works", () => {
    expect(callsYou(s("a", "working"), s("a", "done"))).toBe(true);
    expect(callsYou(s("a", "done"), s("a", "done"))).toBe(false);
    expect(callsYou(undefined, s("a", "working"))).toBe(false);
    expect(callsYou(s("a", "waiting", { detail: "x" }), s("a", "waiting", { detail: "y" }))).toBe(true);
    expect(callsYou(s("a", "done"), null)).toBe(false);
  });

  it("rolls up and picks the most urgent per feature", () => {
    const list = [s("a", "working"), s("b", "waiting"), s("c", "done", { feature: "FEAT-2" })];
    expect(rollUp(list)).toEqual({ working: 1, waiting: 1, done: 1, error: 0 });
    expect(mostUrgent(ofFeature(list, "/r", "FEAT-1"))?.pane).toBe("b");
    expect(mostUrgent([])).toBeNull();
  });

  it("offers hooks only for agents on this Mac that lack them", () => {
    const v: AgentHooks = {
      ready: true,
      agents: [
        { agent: "claude_code", name: "Claude Code", found: true, installed: false, anywhere: false, untrusted: false, outdated: false, config: "" },
        { agent: "codex", name: "Codex", found: false, installed: false, anywhere: false, untrusted: false, outdated: false, config: "" },
      ],
    };
    expect(missingHooks(v)).toEqual(["Claude Code"]);
    expect(missingHooks({ ...v, ready: false })).toEqual([]);
  });

  it("offers an update for hooks that miss a newer one, and a trust step for hooks the agent won't run", () => {
    const on = { found: true, installed: true, anywhere: true, config: "" };
    const v: AgentHooks = {
      ready: true,
      agents: [
        { agent: "claude_code", name: "Claude Code", ...on, untrusted: false, outdated: true },
        { agent: "codex", name: "Codex", ...on, untrusted: true, outdated: false },
      ],
    };
    expect(missingHooks(v)).toEqual(["Claude Code"]);
    expect(untrustedHooks(v)).toEqual(["Codex"]);
    expect(untrustedHooks({ ...v, agents: v.agents.map((a) => ({ ...a, untrusted: false })) })).toEqual([]);
    expect(untrustedHooks(undefined)).toEqual([]);
  });
});
