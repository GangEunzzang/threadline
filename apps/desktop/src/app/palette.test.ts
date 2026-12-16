import { describe, expect, it } from "vitest";
import { filterCommands, hitTarget, mergeResults, score, type Command } from "./palette";

const cmd = (label: string): Command => ({ id: label, label, group: "Actions", run: () => undefined });

describe("palette", () => {
  it("ranks prefix, then substring, then in-order letters", () => {
    expect(score("New feature", "new")).toBe(0);
    expect(score("Open design system", "design")).toBeGreaterThan(1);
    expect(score("Design system", "dsys")).toBe(3);
    expect(score("Inbox", "zz")).toBeNull();
    expect(filterCommands([cmd("Theme: Dark"), cmd("Design system"), cmd("Designs")], "des").map((c) => c.label)).toEqual(["Designs", "Design system"]);
  });
});

describe("mergeResults", () => {
  it("orders groups by their best fit and caps each group", () => {
    const go = (label: string): Command => ({ id: label, label, group: "Go to", run: () => undefined });
    const screen = (label: string, rank: number): Command => ({ id: `s-${label}`, label, group: "Screens", rank, run: () => undefined });
    const out = mergeResults([go("Settings"), go("Docs")], [screen("Profile settings", 75), screen("Settings", 100)], "settings");
    expect(out.map((c) => `${c.group}:${c.label}`)).toEqual(["Screens:Settings", "Screens:Profile settings", "Go to:Settings"]);
    expect(mergeResults([go("Docs")], [], "")).toHaveLength(1);
  });

  it("opens each kind of hit in its place", () => {
    const hit = { key: "docs/a.md", title: "Install", detail: "", anchor: "install", score: 80 };
    expect(hitTarget({ ...hit, kind: "heading" })).toEqual({ group: "Docs", to: { name: "docs", path: "docs/a.md", anchor: "install" } });
    expect(hitTarget({ ...hit, kind: "screen", key: "cart" })?.to).toEqual({ name: "screen", screen: "cart" });
    expect(hitTarget({ ...hit, kind: "feature" })).toBeNull();
  });
});
