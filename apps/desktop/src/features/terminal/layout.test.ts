import { describe, expect, it } from "vitest";
import type { TermLayout } from "@threadline/api-client";
import { activeTab, addTab, allPanes, closePane, closeTab, focusPane, hasSession, newPane, place, setRatio, split } from "./layout";
import { fresh, restoredBlock } from "./stream";

const shell = () => newPane({ kind: "shell" });

describe("terminal layout", () => {
  it("adds tabs, splits right and down, and closes panes back to one", () => {
    const a = shell();
    let l: TermLayout = addTab({ tabs: [] }, a);
    const tab = activeTab(l)!.id;
    const b = shell();
    const c = shell();
    l = split(l, tab, a.id, "right", b);
    l = split(l, tab, b.id, "down", c);
    expect(allPanes(l).map((p) => p.id)).toEqual([a.id, b.id, c.id]);
    expect(activeTab(l)!.focus).toBe(c.id);
    const root = activeTab(l)!.root;
    expect(root.type === "split" && root.dir).toBe("right");
    expect(root.type === "split" && root.b.type === "split" && root.b.dir).toBe("down");

    l = closePane(l, c.id);
    expect(allPanes(l).map((p) => p.id)).toEqual([a.id, b.id]);
    expect(activeTab(l)!.focus).toBe(a.id);
    l = closePane(l, a.id);
    expect(activeTab(l)!.root).toEqual({ type: "pane", pane: b });
    l = closePane(l, b.id);
    expect(l.tabs).toEqual([]);
    expect(l.active).toBeUndefined();
  });

  it("moves to the next tab when the open one closes", () => {
    const [a, b, c] = [shell(), shell(), shell()];
    let l = addTab(addTab(addTab({ tabs: [] }, a), b), c);
    const [t1, t2, t3] = l.tabs.map((t) => t.id) as [string, string, string];
    l = focusPane(l, t2, b.id);
    l = closeTab(l, t2);
    expect(l.tabs.map((t) => t.id)).toEqual([t1, t3]);
    expect(l.active).toBe(t3);
    l = closeTab(l, t3);
    expect(l.active).toBe(t1);
  });

  it("keeps split ratios within reach", () => {
    const [a, b] = [shell(), shell()];
    let l = addTab({ tabs: [] }, a);
    const tab = l.tabs[0]!.id;
    l = split(l, tab, a.id, "right", b);
    l = setRatio(l, tab, [], 0.99);
    const root = l.tabs[0]!.root;
    expect(root.type === "split" && root.ratio).toBe(0.85);
  });

  it("knows when the chat already has a pane", () => {
    const l = addTab({ tabs: [] }, newPane({ kind: "agent", agent: "claude", session: "s1", started: true }));
    expect(hasSession(l, "s1")).toBe(true);
    expect(hasSession(l, "s2")).toBe(false);
  });
});

describe("live output", () => {
  const bytes = (n: number) => new Uint8Array(n).fill(65);
  it("skips what the pane already shows and flags gaps", () => {
    expect(fresh(10, 0, bytes(10))).toEqual({ bytes: null, gap: false });
    expect(fresh(10, 6, bytes(10)).bytes?.length).toBe(6);
    expect(fresh(10, 10, bytes(3)).bytes?.length).toBe(3);
    expect(fresh(10, 12, bytes(3))).toEqual({ bytes: null, gap: true });
  });

  it("shows output from before a restart dimmed, above a divider", () => {
    expect(restoredBlock("a\nb", "Restored")).toBe("\x1b[2ma\r\nb\x1b[0m\r\n\x1b[2m── Restored ──\x1b[0m\r\n");
  });
});

describe("placing panes", () => {
  it("lays out a split tree as boxes with a divider per split", () => {
    const [a, b, c] = [shell(), shell(), shell()];
    let l = addTab({ tabs: [] }, a);
    const tab = l.tabs[0]!.id;
    l = split(l, tab, a.id, "right", b);
    l = split(l, tab, b.id, "down", c);
    l = setRatio(l, tab, [], 0.25);
    const { panes, dividers } = place(l.tabs[0]!.root);
    expect(panes.map((p) => [p.pane.id, p.box])).toEqual([
      [a.id, { x: 0, y: 0, w: 0.25, h: 1 }],
      [b.id, { x: 0.25, y: 0, w: 0.75, h: 0.5 }],
      [c.id, { x: 0.25, y: 0.5, w: 0.75, h: 0.5 }],
    ]);
    expect(dividers.map((d) => [d.path, d.dir, d.at])).toEqual([
      [[], "right", 0.25],
      [["b"], "down", 0.5],
    ]);
  });
});
