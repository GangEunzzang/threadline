import type { LiveSession, WorkThread } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { collected, isSettled, liveOf, outsideRollUp, threadCounts, threadHas, threadMatches, threadTag } from "./model";

const NOW = 100 * 86_400_000;

function thread(over: Partial<WorkThread>): WorkThread {
  return { id: "issue:NEX-1", kind: "issue", title: "Bulk sends", issue_key: "NEX-1", issue_url: null, branches: ["feature/NEX-1-bulk"], state: "merged", sessions: [], prs: [], commits: 3, areas: [], files: 4, started_ms: NOW - 1000, updated_ms: NOW - 500, adopted: null, ...over };
}

const session = (state: "working" | "waiting" | "done", live: boolean) => ({ id: state, agent: "claude_code", title: "go", branch: null, worktree: "/r", started_ms: 1, ended_ms: 2, state, live, detail: null, prompts: 1, files: 0, commits: [], backfilled: false });

describe("collected threads", () => {
  it("sorts into the same filters as features, keeping the last week in view", () => {
    const merged = thread({});
    const mergedOld = thread({ updated_ms: NOW - 9 * 86_400_000 });
    const review = thread({ state: "in_review", updated_ms: NOW - 20 * 86_400_000 });
    const waiting = thread({ state: "waiting" });
    const quietOld = thread({ state: "quiet", updated_ms: NOW - 10 * 86_400_000 });
    expect([merged, mergedOld, review, waiting, quietOld].map((t) => threadMatches(t, "all", NOW))).toEqual([true, false, true, true, false]);
    expect(threadMatches(waiting, "needs", NOW) && !threadMatches(review, "needs", NOW)).toBe(true);
    expect(threadMatches(review, "review", NOW) && threadMatches(merged, "done", NOW) && threadMatches(mergedOld, "done", NOW) && isSettled(quietOld)).toBe(true);
    expect(threadMatches(thread({ state: "working" }), "running", NOW)).toBe(true);
  });

  it("leaves adopted threads to their features", () => {
    expect(collected([thread({}), thread({ id: "branch:x", adopted: "FEAT-2" })]).map((t) => t.id)).toEqual(["issue:NEX-1"]);
    expect(collected(undefined)).toEqual([]);
  });

  it("finds by issue key, pull request number, branch or title", () => {
    const t = thread({ prs: [{ number: 31, title: "Bulk", url: "", state: "merged", branch: "feature/NEX-1-bulk", at_ms: 1 }] });
    expect(["nex-1", "#31", "31", "bulk s", "NEX-1-bulk", ""].map((q) => threadHas(t, q))).toEqual([true, true, true, true, true, true]);
    expect(["#32", "retry", "NEX-2"].map((q) => threadHas(t, q))).toEqual([false, false, false]);
  });

  it("names and counts what a thread holds", () => {
    const prs = [
      { number: 31, title: "a", url: "", state: "merged" as const, branch: "b", at_ms: 1 },
      { number: 34, title: "b", url: "", state: "draft" as const, branch: "c", at_ms: 2 },
    ];
    expect(threadTag(thread({}))).toBe("NEX-1");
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
