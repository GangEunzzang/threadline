import type { LiveSession, WorkThread } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { collected, isSettled, liveOf, outsideRollUp, storedParts, threadCounts, threadHas, threadMatches, threadTag } from "./model";

const NOW = 100 * 86_400_000;

function thread(over: Partial<WorkThread>): WorkThread {
  return { id: "issue:ENG-1", kind: "issue", title: "Bulk sends", issue_key: "ENG-1", issue_url: null, branches: ["feature/ENG-1-bulk"], state: "merged", sessions: [], prs: [], commits: 3, areas: [], files: 4, started_ms: NOW - 1000, updated_ms: NOW - 500, adopted: null, ...over };
}

const session = (state: "working" | "waiting" | "done", live: boolean) => ({ id: state, agent: "claude_code", title: "go", branch: null, worktree: "/r", started_ms: 1, ended_ms: 2, state, live, detail: null, prompts: 1, files: 0, commits: [], backfilled: false });

describe("collected threads", () => {
  it("sorts into the same filters as features, and All holds every one of them", () => {
    const merged = thread({});
    const mergedOld = thread({ updated_ms: NOW - 9 * 86_400_000 });
    const review = thread({ state: "in_review", updated_ms: NOW - 20 * 86_400_000 });
    const waiting = thread({ state: "waiting" });
    const quietOld = thread({ state: "quiet", updated_ms: NOW - 10 * 86_400_000 });
    const all = [merged, mergedOld, review, waiting, quietOld, thread({ state: "working" })];
    const count = (f: Parameters<typeof threadMatches>[1]) => all.filter((t) => threadMatches(t, f)).length;
    expect(count("all")).toBe(all.length);
    for (const f of ["needs", "running", "review", "done"] as const) expect(count(f)).toBeLessThanOrEqual(count("all"));
    expect(count("done")).toBe(3);
    expect(threadMatches(waiting, "needs") && !threadMatches(review, "needs")).toBe(true);
    expect(threadMatches(review, "review") && threadMatches(merged, "done") && threadMatches(mergedOld, "done") && isSettled(quietOld)).toBe(true);
    expect(threadMatches(thread({ state: "working" }), "running")).toBe(true);
  });

  it("says what is stored only from what the app data holds", () => {
    const stored = { dir: "/d", sessions: 0, prompts: 0, bytes: 0 };
    expect(storedParts({ stored, commits: 0, prs: 0, collected_ms: null })).toBeNull();
    expect(storedParts({ stored: { ...stored, bytes: 2048 }, commits: 927, prs: 471, collected_ms: 5 })).toEqual({ commits: 927, prs: 471, sessions: 0, prompts: 0 });
    expect(storedParts({ stored: { ...stored, sessions: 1, prompts: 2, bytes: 90 }, commits: 0, prs: 0, collected_ms: null })).toEqual({ commits: 0, prs: 0, sessions: 1, prompts: 2 });
  });

  it("leaves adopted threads to their features", () => {
    expect(collected([thread({}), thread({ id: "branch:x", adopted: "FEAT-2" })]).map((t) => t.id)).toEqual(["issue:ENG-1"]);
    expect(collected(undefined)).toEqual([]);
  });

  it("finds by issue key, pull request number, branch or title", () => {
    const t = thread({ prs: [{ number: 31, title: "Bulk", url: "", state: "merged", branch: "feature/ENG-1-bulk", at_ms: 1 }] });
    expect(["eng-1", "#31", "31", "bulk s", "ENG-1-bulk", ""].map((q) => threadHas(t, q))).toEqual([true, true, true, true, true, true]);
    expect(["#32", "retry", "ENG-2"].map((q) => threadHas(t, q))).toEqual([false, false, false]);
  });

  it("names and counts what a thread holds", () => {
    const prs = [
      { number: 31, title: "a", url: "", state: "merged" as const, branch: "b", at_ms: 1 },
      { number: 34, title: "b", url: "", state: "draft" as const, branch: "c", at_ms: 2 },
    ];
    expect(threadTag(thread({}))).toBe("ENG-1");
    expect(threadTag(thread({ issue_key: null, kind: "pull_request", prs }))).toBe("#34");
    expect(threadTag(thread({ issue_key: null, kind: "branch" }))).toBe("");
    expect(threadCounts(thread({ prs, sessions: [session("done", false)] }))).toEqual({ sessions: 1, commits: 3, prs: 2, merged: 1, open: 1 });
  });

  it("puts a waiting session ahead of a working one", () => {
    expect(liveOf(thread({ sessions: [session("done", false), session("working", true), session("waiting", true)] }))?.state).toBe("waiting");
    expect(liveOf(thread({ sessions: [session("done", false)] }))).toBeNull();
    const live = (state: "working" | "waiting"): LiveSession => ({ repo: "/r", session: state, agent: "codex", state, title: "", detail: null, branch: null, thread: "branch:main", at_ms: 1 });
    expect(outsideRollUp([live("working"), live("working"), live("waiting")])).toEqual({ working: 2, waiting: 1 });
    expect(outsideRollUp(undefined)).toEqual({ working: 0, waiting: 0 });
  });
});
