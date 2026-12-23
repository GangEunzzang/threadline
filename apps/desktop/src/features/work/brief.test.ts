import type { FeatureView, Finished, MapView, RepoInfo } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { briefOf } from "./brief";

const repo: RepoInfo = { path: "/r/shop", name: "shop", branch: "main" };
const stage = (id: string, status: string, code = "") => ({ id, status, note: code, say: { code, vars: {} } });

function feature(id: string, over: Partial<FeatureView> & { stages?: unknown[] }): FeatureView {
  return {
    id,
    title: `Title ${id}`,
    group: "needs_you",
    stages: [stage("spec", "done"), stage("design", "skipped"), stage("build", "done"), stage("qa", "done"), stage("ship", "waiting")],
    updated_ms: 1000,
    automation: null,
    paused: null,
    last_run: null,
    ...over,
  } as unknown as FeatureView;
}

describe("the brief", () => {
  it("puts questions first and what failed last, counts what failed among what waits and lists what changed once", () => {
    const ship = feature("FEAT-1", { updated_ms: 100, spec_approved: true, build_started: true, qa_verified: true, stages: [stage("spec", "done"), stage("design", "skipped"), stage("build", "done"), stage("qa", "done"), stage("ship", "needs_you", "ship_ready")] } as Partial<FeatureView>);
    const asked = feature("FEAT-2", { updated_ms: 300, asked: { kind: "question", text: "Which one?", at_ms: 1 }, spec_approved: true, build_started: true, stages: [stage("spec", "done"), stage("design", "skipped"), stage("build", "needs_you", "build_asked"), stage("qa", "waiting"), stage("ship", "waiting")] } as Partial<FeatureView>);
    const failed = feature("FEAT-3", { updated_ms: 200, spec_approved: true, build_started: true, last_run: { ok: false, running: false } as FeatureView["last_run"], stages: [stage("spec", "done"), stage("design", "skipped"), stage("build", "failed", "build_failed"), stage("qa", "waiting"), stage("ship", "waiting")] } as Partial<FeatureView>);
    const moved = feature("FEAT-4", { group: "in_progress", updated_ms: 5000, last_run: { running: true } as FeatureView["last_run"], stages: [stage("spec", "done"), stage("design", "skipped"), stage("build", "active", "build_working"), stage("qa", "waiting"), stage("ship", "waiting")] } as Partial<FeatureView>);
    const built: Finished = { end: null, key: "FEAT-4#9", kind: "build", feature: "FEAT-4", title: "Title FEAT-4", ok: true, at_ms: 4000, url: null, detail: "" };
    const old: Finished = { ...built, key: "FEAT-4#1", at_ms: 10 };
    const map = { living: { updates: [{ id: 1, at_ms: 3000, causes: [], changes: [{ kind: "new", screen: "s", name: "Cart", route: "/cart", area: "Shop", causes: [] }], undone: false, seen: false }] } } as unknown as MapView;
    const b = briefOf([{ repo, data: [ship, asked, failed, moved] }], [{ repo, data: [built, old] }], [{ repo, data: map }], 2000);
    expect(b.needs.map((r) => r.f.id)).toEqual(["FEAT-2", "FEAT-1", "FEAT-3"]);
    expect(b.blocked).toBe(1);
    expect(b.changes.map((c) => c.kind)).toEqual(["finished", "map"]);
  });
});
