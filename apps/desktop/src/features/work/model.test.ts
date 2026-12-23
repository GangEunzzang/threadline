import type { FeatureView, RepoInfo, StageView, WorkThread } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { branchOf, collapseDone, crewOf, doneUnits, filterCounts, FILTERS, inProgress, isUnreadDone, matches, rowsOf, sortRows, whoOf } from "./model";

const repo: RepoInfo = { path: "/r/shop", name: "shop", branch: "main" };

function stages(over: Partial<Record<StageView["id"], StageView["status"]>>): StageView[] {
  return (["spec", "design", "build", "qa", "ship"] as const).map((id) => ({ id, status: over[id] ?? "waiting", note: "", say: { code: "", vars: {} } }) as unknown as StageView);
}

function feature(id: string, over: Partial<FeatureView> = {}): FeatureView {
  return { id, title: id, stages: stages({ spec: "done", build: "active" }), group: "in_progress", last_run: null, checks: null, shipped: null, waiting_for: null, asked: null, paused: null, design: null, build_started: true, updated_ms: 0, questions: [], spec: "## What\n- A thing", reviewing: false, parent: null, workers: [], ...over } as unknown as FeatureView;
}

const run = (running: boolean) => ({ running, branch: "thread/feat-1-cart", agent: "claude" }) as FeatureView["last_run"];

describe("all work", () => {
  it("shows a lead as running while its workers run", () => {
    const lead = feature("FEAT-1", { workers: ["FEAT-2", "FEAT-3", "FEAT-4"] });
    const workers = [feature("FEAT-2", { parent: "FEAT-1", last_run: run(true) }), feature("FEAT-3", { parent: "FEAT-1", last_run: run(true) }), feature("FEAT-4", { parent: "FEAT-1" })];
    expect(crewOf(lead, [lead, ...workers])).toEqual({ total: 3, working: 2 });
    expect(crewOf(lead, [lead, workers[2]!])).toBeNull();
    expect(crewOf(workers[0]!, [lead, ...workers])).toBeNull();
    const [row] = rowsOf(repo, [lead, ...workers]);
    expect([row?.who, row?.crew]).toEqual(["running", { total: 3, working: 2 }]);
  });

  it("says who is on each feature", () => {
    expect(whoOf(feature("A", { last_run: run(true) }), null)).toBe("running");
    expect(whoOf(feature("A", { waiting_for: [] }), null)).toBe("queued");
    expect(whoOf(feature("A", { group: "shipped" }), null)).toBe("done");
    expect(whoOf(feature("A"), null)).toBe("idle");
    const [row] = rowsOf(repo, [feature("A", { stages: stages({ spec: "needs_you" }) })]);
    expect(row?.who).toBe("you");
  });

  it("filters by needs me, running, in review and done", () => {
    const pr = { method: "pull_request", url: "https://github.com/o/r/pull/42", merged_ms: null, closed: false, stale: false } as unknown as FeatureView["shipped"];
    const rows = rowsOf(repo, [
      feature("NEED", { stages: stages({ spec: "needs_you" }) }),
      feature("RUN", { last_run: run(true) }),
      feature("PR", { shipped: pr }),
      feature("SHIP", { group: "shipped" }),
    ]);
    const ids = (f: Parameters<typeof matches>[1]) => rows.filter((r) => matches(r, f)).map((r) => r.f.id);
    expect(ids("all")).toEqual(["NEED", "RUN", "PR", "SHIP"]);
    expect(ids("needs")).toEqual(["NEED"]);
    expect(ids("running")).toEqual(["RUN"]);
    expect(ids("review")).toEqual(["PR"]);
    expect(ids("done")).toEqual(["SHIP"]);
  });

  it("counts every filter from one place, and All is never smaller than another", () => {
    const rows = rowsOf(repo, [feature("NEED", { stages: stages({ spec: "needs_you" }) }), feature("SHIP", { group: "shipped" })]);
    const thread = (state: string, n: number) => ({ id: `pr:${n}`, state, adopted: null }) as unknown as WorkThread;
    const threads = [...Array.from({ length: 396 }, (_, n) => thread("merged", n)), thread("in_review", 900), thread("working", 901)];
    const counts = filterCounts(rows, threads);
    expect(counts).toEqual({ all: 400, needs: 1, running: 1, review: 1, done: 397 });
    for (const f of FILTERS) expect(counts.all).toBeGreaterThanOrEqual(counts[f]);
    expect(inProgress(rows, threads)).toBe(3);
  });

  it("puts what waits on you first, then running work, newest first", () => {
    const rows = rowsOf(repo, [feature("IDLE", { updated_ms: 9 }), feature("RUN", { last_run: run(true), updated_ms: 1 }), feature("NEED", { stages: stages({ spec: "needs_you" }), updated_ms: 2 })]);
    expect(sortRows(rows).map((r) => r.f.id)).toEqual(["NEED", "RUN", "IDLE"]);
  });

  it("orders what waits on you by what is asked: questions, ready to ship, approvals, then what failed; newest first inside each", () => {
    const asked = feature("ASKED", { asked: { kind: "question", text: "Which one?", at_ms: 1 }, spec_approved: true, build_started: true, stages: stages({ spec: "done", build: "needs_you" }), updated_ms: 1 } as Partial<FeatureView>);
    const failed = feature("FAILED", { spec_approved: true, build_started: true, last_run: run(false), stages: stages({ spec: "done", build: "failed" }), updated_ms: 9 } as Partial<FeatureView>);
    const older = feature("SPEC-OLD", { stages: stages({ spec: "needs_you" }), updated_ms: 2 });
    const newer = feature("SPEC-NEW", { stages: stages({ spec: "needs_you" }), updated_ms: 5 });
    const rows = sortRows(rowsOf(repo, [failed, older, newer, asked]));
    expect(rows.map((r) => `${r.f.id}:${r.need?.kind}`)).toEqual(["ASKED:decide", "SPEC-NEW:approve", "SPEC-OLD:approve", "FAILED:failed"]);
  });

  it("counts an agent CLI in the feature's terminal", () => {
    const term = (feature: string, state: "working" | "waiting") => ({ pane: `p-${feature}`, repo: repo.path, feature, agent: "codex", state, at_ms: 1 });
    const rows = rowsOf(repo, [feature("WORK"), feature("WAIT", { stages: stages({ spec: "needs_you" }) }), feature("ELSEWHERE")], [term("WORK", "working"), term("WAIT", "waiting"), { ...term("ELSEWHERE", "waiting"), repo: "/other" }]);
    expect(rows.map((r) => r.who)).toEqual(["running", "you", "idle"]);
    expect(rows[1]?.need?.text).toBe("Codex is waiting for you in the terminal");
    expect(rows[0]?.term?.agent).toBe("codex");
  });

  it("shows the pull request number, else the branch", () => {
    expect(branchOf(feature("A", { shipped: { url: "https://github.com/o/r/pull/42" } as FeatureView["shipped"] }))).toEqual({ pr: "#42", branch: null });
    expect(branchOf(feature("A", { last_run: run(false) }))).toEqual({ pr: null, branch: "thread/feat-1-cart" });
    expect(branchOf(feature("A"))).toEqual({ pr: null, branch: null });
  });
});

describe("done inbox", () => {
  it("is unread after the last mark-all, unless reviewed; marked unread stays unread", () => {
    const s = { since: 100, marks: { a: true, b: false } };
    expect(isUnreadDone(s, "x", 150)).toBe(true);
    expect(isUnreadDone(s, "x", 50)).toBe(false);
    expect(isUnreadDone(s, "a", 150)).toBe(false);
    expect(isUnreadDone(s, "b", 50)).toBe(true);
  });
});

describe("finished work", () => {
  it("folds a repeated outcome into one row and counts runs and features apart", () => {
    const item = (key: string, feature: string | null, kind: string, ok: boolean, at_ms: number) => ({ repo, item: { key, feature, kind, ok, at_ms, title: feature ?? "Map", url: null, detail: "" } }) as unknown as Parameters<typeof collapseDone>[0][number];
    const entries = collapseDone([item("a", "FEAT-1", "checks", false, 5), item("b", "FEAT-1", "checks", false, 4), item("c", "FEAT-1", "build", true, 3), item("d", "FEAT-2", "build", true, 2), item("e", null, "map_run", true, 1)]);
    expect(entries.map((e) => [e.item.key, e.same.length])).toEqual([["a", 1], ["c", 0], ["d", 0], ["e", 0]]);
    expect(doneUnits(entries)).toEqual({ runs: 4, features: 2 });
  });
});
