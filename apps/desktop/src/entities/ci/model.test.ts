import type { CiCheck, CiView, PrWatch } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { asksAutoMerge, failingNames, holdOf, mostPressing, prNumber, progress, watchedFor, watchedOf } from "./model";

const check = (name: string, state: CiCheck["state"]): CiCheck => ({ name, state, url: null, job: null, summary: null });

function pr(number: number, patch: Partial<PrWatch> = {}): PrWatch {
  return { number, title: "Retry failed exports", url: `https://github.com/acme/orders-api/pull/${number}`, branch: "mina/eng-41-retry", base: "main", head: "1a2b3c", draft: false, state: "running", checks: [], review: "none", merge_state: "unstable", host_auto_merge: false, feature: null, merge_error: null, ...patch };
}

const view = (prs: PrWatch[], settings: Partial<CiView["settings"]> = {}): CiView => ({ settings: { watch: true, auto_merge: false, auto_merge_asked: false, merge_method: null, ...settings }, prs, problem: null, checked_ms: 1, methods: [], method: null });

describe("pull request checks", () => {
  it("reads the number from a pull request's address", () => {
    expect(prNumber("https://github.com/acme/orders-api/pull/14")).toBe(14);
    expect(prNumber("https://github.com/acme/orders-api/pull/14/files")).toBe(14);
    expect(prNumber("https://example.test/feat/x")).toBeNull();
    expect(prNumber(null)).toBeNull();
  });

  it("puts the failing pull request of a thread first", () => {
    const prs = [pr(11, { state: "ready" }), pr(14, { state: "failed" }), pr(12, { state: "running" })];
    expect(mostPressing(prs)?.number).toBe(14);
    expect(mostPressing([])).toBeNull();
    expect(watchedOf(view(prs), { prs: [{ number: 12, title: "", url: "", state: "open", branch: "", at_ms: 0 }] }).map((p) => p.number)).toEqual([12]);
  });

  it("finds a feature's pull request by what it shipped, then by its branch", () => {
    const v = view([pr(14), pr(15, { branch: "thread/feat-3" })]);
    const shipped = { id: "FEAT-2", shipped: { url: "https://github.com/acme/orders-api/pull/14" }, last_run: null } as never;
    expect(watchedFor(v, shipped)?.number).toBe(14);
    const fromTerminal = { id: "FEAT-3", shipped: null, last_run: { branch: "thread/feat-3" } } as never;
    expect(watchedFor(v, fromTerminal)?.number).toBe(15);
    expect(watchedFor(v, { id: "FEAT-4", shipped: null, last_run: null } as never)).toBeNull();
  });

  it("says what holds a pull request whose checks passed", () => {
    expect(holdOf(pr(1, { state: "passed", review: "changes_requested" }))).toBe("changes");
    expect(holdOf(pr(1, { state: "passed", merge_state: "blocked" }))).toBe("review");
    expect(holdOf(pr(1, { state: "passed", merge_state: "dirty" }))).toBe("conflicts");
    expect(holdOf(pr(1, { state: "passed", merge_state: "behind" }))).toBe("behind");
    expect(holdOf(pr(1, { state: "passed", draft: true }))).toBe("draft");
    expect(holdOf(pr(1, { state: "ready" }))).toBeNull();
  });

  it("counts finished checks without the skipped ones", () => {
    const p = pr(1, { checks: [check("unit", "fail"), check("lint", "pass"), check("e2e", "pending"), check("docs", "skipped")] });
    expect(progress(p)).toEqual({ done: 2, all: 3 });
    expect(failingNames(p)).toEqual(["unit"]);
  });

  it("asks about merging automatically once, when a pull request is ready", () => {
    expect(asksAutoMerge(view([pr(1, { state: "ready" })]))).toBe(true);
    expect(asksAutoMerge(view([pr(1, { state: "passed" })]))).toBe(false);
    expect(asksAutoMerge(view([pr(1, { state: "ready" })], { auto_merge_asked: true }))).toBe(false);
    expect(asksAutoMerge(view([pr(1, { state: "ready" })], { auto_merge: true }))).toBe(false);
    expect(asksAutoMerge(undefined)).toBe(false);
  });
});
