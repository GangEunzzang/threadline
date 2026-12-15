import type { FeatureScreen, ScreenChange, VisualDiff } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { changedPercent, groupScreens, openChange } from "./visual";

const diff = (kind: VisualDiff["kind"], share: number): VisualDiff => ({ base: kind === "new" ? null : "b", base_ms: null, kind, share, shots: [] });
const screen = (id: string, visual: VisualDiff | null, added = false): FeatureScreen => ({ id, name: id, route: `/${id}`, runnable: true, runs: [], before: null, after: null, journeys: [], added, visual });

describe("screens a feature changed", () => {
  it("groups by what the capture shows, most changed first", () => {
    const g = groupScreens([screen("a", diff("changed", 0.05)), screen("b", diff("same", 0)), screen("c", null), screen("d", diff("changed", 0.4)), screen("e", diff("new", 1), true), screen("f", null, true)]);
    expect(g.changed.map((s) => s.id)).toEqual(["d", "a"]);
    expect(g.added.map((s) => s.id)).toEqual(["e"]);
    expect(g.same.map((s) => s.id)).toEqual(["b"]);
    expect(g.pending.map((s) => s.id)).toEqual(["c", "f"]);
  });

  it("rounds shares without saying 0% or 100% for a partial change", () => {
    expect(changedPercent(0.002)).toBe(1);
    expect(changedPercent(0.123)).toBe(12);
    expect(changedPercent(0.999)).toBe(99);
    expect(changedPercent(1)).toBe(100);
  });

  it("badges a screen for an open feature whose capture looks different", () => {
    const c = (feature: string, shipped: boolean, kind: VisualDiff["kind"] | null): ScreenChange => ({ feature, title: feature, shipped, visual: kind ? { kind, share: 0.2, run: "r" } : null });
    expect(openChange([c("FEAT-1", true, "changed"), c("FEAT-2", false, "same"), c("FEAT-3", false, "changed")])?.feature).toBe("FEAT-3");
    expect(openChange([c("FEAT-1", false, null)])).toBeNull();
  });
});
