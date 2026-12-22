import type { CiView, FeatureView, PrWatch, ThreadDetail, WorkThread } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { docsTouched, hasWork, updateDraft, workFor, type UpdateWords } from "./work";

const thread = (over: Partial<WorkThread>): WorkThread => ({ id: "issue:ABC-1", kind: "issue", title: "Bulk export", issue_key: "ABC-1", issue_url: null, branches: [], state: "in_review", sessions: [], prs: [], commits: 0, areas: [], files: 0, started_ms: 0, updated_ms: 0, adopted: null, ...over });
const feature = (id: string, key: string | null) => ({ id, title: `Feature ${id}`, issue: key ? { source: "linear", key, title: "", body: "", url: "", labels: [] } : null }) as unknown as FeatureView;
const watch = (number: number, over: Partial<PrWatch> = {}) => ({ number, title: `PR ${number}`, url: `https://example.com/pull/${number}`, branch: "b", base: "main", head: "h", draft: false, state: "passed", checks: [], feature: null, merge_state: "", host_auto_merge: false, merge_error: null, ...over }) as unknown as PrWatch;
const session = { id: "s" } as unknown as WorkThread["sessions"][number];

const words: UpdateWords = { heading: "Update", prs: "Pull requests", changed: "What changed", decisions: "Decisions", docs: "Docs touched", totals: "{commits} commits in {sessions} sessions.", commits: "{commits} commits.", pr: { open: "open", draft: "draft", merged: "merged", closed: "closed" }, ci: { none: "", running: "checks running", failed: "checks failing", passed: "checks passing", ready: "ready to merge" } };

describe("an issue's Threadline side", () => {
  it("gathers features, collected threads and pull requests by the issue's key, whatever the case", () => {
    const threads = [thread({ issue_key: "abc-1", sessions: [session, session], commits: 3, prs: [{ number: 12, title: "Export", url: "u12", state: "open", branch: "b", at_ms: 1 }] }), thread({ id: "issue:ABC-2", issue_key: "ABC-2" })];
    const ci = { prs: [watch(12, { state: "failed" }), watch(13, { feature: "FEAT-1" as never }), watch(99)] } as unknown as CiView;
    const w = workFor("ABC-1", [feature("FEAT-1", "ABC-1"), feature("FEAT-2", "ABC-9")], threads, ci);
    expect(w.features.map((f) => f.id)).toEqual(["FEAT-1"]);
    expect(w.threads.map((t) => t.id)).toEqual(["issue:ABC-1"]);
    expect(w.prs.map((p) => [p.number, p.state, p.watch?.state])).toEqual([[13, "open", "passed"], [12, "open", "failed"]]);
    expect([w.sessions, w.commits]).toEqual([2, 3]);
    expect(hasWork(w)).toBe(true);
    expect(hasWork(workFor("ABC-7", [], threads, ci))).toBe(false);
  });

  it("shows an adopted thread once, as its feature", () => {
    const w = workFor("ABC-1", [feature("FEAT-3", null)], [thread({ adopted: "FEAT-3" as never })], undefined);
    expect(w.features.map((f) => f.id)).toEqual(["FEAT-3"]);
    expect(w.threads).toEqual([]);
  });
});

describe("the update that is offered for posting", () => {
  const detail = { commits: [{ sha: "a", subject: "Add the export job", at_ms: 2, files: ["src/export.ts", "docs/exports.md"] }, { sha: "b", subject: "Add the export job", at_ms: 1, files: ["README.md"] }, { sha: "c", subject: "Stream rows to storage", at_ms: 3, files: [] }] } as unknown as ThreadDetail;

  it("lists pull requests with their checks, what changed, decisions and docs", () => {
    const w = workFor("ABC-1", [], [thread({ sessions: [session], commits: 3, prs: [{ number: 12, title: "Export", url: "https://example.com/pull/12", state: "open", branch: "b", at_ms: 1 }, { number: 9, title: "Spike", url: "https://example.com/pull/9", state: "merged", branch: "b", at_ms: 0 }] })], { prs: [watch(12, { state: "failed" })] } as unknown as CiView);
    expect(updateDraft(w, [detail], [{ title: "Stream instead of buffering" }], words)).toBe(
      ["**Update**", "", "3 commits in 1 sessions.", "", "**Pull requests**", "- [#12 Export](https://example.com/pull/12) — open · checks failing", "- [#9 Spike](https://example.com/pull/9) — merged", "", "**What changed**", "- Stream rows to storage", "- Add the export job", "", "**Decisions**", "- Stream instead of buffering", "", "**Docs touched**", "- `docs/exports.md`", "- `README.md`"].join("\n"),
    );
  });

  it("says only what there is", () => {
    expect(updateDraft(workFor("ABC-1", [], [], undefined), [], [], words)).toBe("**Update**");
    expect(docsTouched([detail])).toEqual(["docs/exports.md", "README.md"]);
  });
});
