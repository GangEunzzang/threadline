import { describe, expect, it } from "vitest";
import type { SessionHit } from "@threadline/api-client";
import { filterCommands, hitTarget, mergeResults, score, SESSION_RANK, sessionRow, type Command } from "./palette";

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

  it("shows a session by its title, with the repository when it is another one", () => {
    const hit = { repo: "/r/api", repo_name: "api", agent: "codex", id: "s1", title: " Shipping rates ", messages: [{ n: 1, role: "agent", at_ms: null, parts: [{ text: "…rate 0 for ", hit: false }, { text: "free shipping", hit: true }] }] } as unknown as SessionHit;
    expect(sessionRow(hit, "Untitled session", "/r/shop")).toEqual({ id: "session-/r/api-codex-s1", label: "Shipping rates", hint: "api · …rate 0 for free shipping" });
    expect(sessionRow({ ...hit, title: "", messages: [] }, "Untitled session", "/r/api")).toEqual({ id: "session-/r/api-codex-s1", label: "Untitled session", hint: "" });
  });

  it("lists sessions after what fits by name", () => {
    const session: Command = { id: "session-1", label: "Cart total", group: "Sessions", rank: SESSION_RANK, run: () => undefined };
    const merged = mergeResults([cmd("Open cart settings")], [session], "cart");
    expect(merged.map((c) => c.group)).toEqual(["Actions", "Sessions"]);
  });
});
