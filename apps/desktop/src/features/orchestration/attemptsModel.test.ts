import { describe, expect, it } from "vitest";
import type { AttemptGroupView, AttemptView, Detection, UsageReport } from "@threadline/api-client";
import { allSettled, atLimit, canKeep, checksTone, defaultPicks, diffLines, openGroup, smallest, taskLine } from "./attemptsModel";

const agent = (id: string, installed = true): Detection => ({ agent: id, label: id, installed, version: null, live_input: false });

function attempt(over: Partial<AttemptView>): AttemptView {
  return { id: "FEAT-2", agent: "claude_code", model: null, state: "done", said: null, question: null, files: [], added: 0, removed: 0, checks: null, folder: "/w", branch: "b", folder_exists: true, winner: false, kept: false, limited_until: null, ...over };
}

function group(attempts: AttemptView[], closed = false): AttemptGroupView {
  return { group: 1, task: "t", started_ms: 0, attempts, review: null, closed, winner: null };
}

describe("attempts", () => {
  it("starts with one attempt per installed agent, or the same agent twice", () => {
    expect(defaultPicks([agent("claude_code"), agent("codex")]).map((p) => p.agent)).toEqual(["claude_code", "codex"]);
    expect(defaultPicks([agent("claude_code"), agent("codex", false)]).map((p) => p.agent)).toEqual(["claude_code", "claude_code"]);
    expect(defaultPicks([agent("claude_code"), agent("codex")], new Set(["claude_code"])).map((p) => p.agent)).toEqual(["codex", "codex"]);
  });

  it("knows which agents are at their limit right now", () => {
    const report = (a: string, used: number, resets: number | null): UsageReport => ({ agent: a, status: "ok", windows: [{ kind: "five_hour", scope: null, used_percent: used, resets_ms: resets, minutes: 300 }], plan: null, source: "account", checked_ms: 0, detail: null }) as UsageReport;
    expect([...atLimit([report("codex", 100, 2000), report("claude_code", 40, null)], 1000)]).toEqual(["codex"]);
    expect(atLimit([report("codex", 100, 500)], 1000).size).toBe(0);
  });

  it("only offers to keep attempts that stopped and still have their folder", () => {
    expect(canKeep(attempt({}))).toBe(true);
    expect(canKeep(attempt({ state: "working" }))).toBe(false);
    expect(canKeep(attempt({ folder_exists: false }))).toBe(false);
    expect(allSettled(group([attempt({}), attempt({ state: "failed" })]))).toBe(true);
    expect(allSettled(group([attempt({}), attempt({ state: "waiting" })]))).toBe(false);
    expect(openGroup([group([], true), group([])])?.closed).toBe(false);
  });

  it("names the checks result and the smallest change", () => {
    expect(checksTone(attempt({ checks: { command: "npm test", running: false, ok: false, output: "", duration_ms: 1, at_ms: 0, stale: false } }))).toBe("bad");
    expect(checksTone(attempt({}))).toBe("none");
    const g = group([attempt({ id: "FEAT-2", files: [{ path: "a", added: 40, removed: 2 }], added: 40, removed: 2 }), attempt({ id: "FEAT-3", files: [{ path: "a", added: 9, removed: 1 }], added: 9, removed: 1 })]);
    expect(smallest(g)).toBe("FEAT-3");
  });

  it("shows a task by its first real line", () => {
    expect(taskLine("## Goal\n\nShoppers apply a coupon.\n\n## Done when\n- ")).toBe("Shoppers apply a coupon.");
  });

  it("marks diff lines for colour", () => {
    const kinds = diffLines("diff --git a/x b/x\n@@ -1 +1 @@\n-old\n+new\n same\n").map((l) => l.kind);
    expect(kinds).toEqual(["file", "hunk", "del", "add", "ctx"]);
  });
});
