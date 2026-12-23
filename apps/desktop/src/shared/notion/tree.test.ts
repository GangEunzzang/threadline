import type { NotionSharedItem } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { pagesIn, partly, sharedTree, toggled } from "./tree";

const item = (id: string, parent: string | null = null, over: Partial<NotionSharedItem> = {}): NotionSharedItem => ({ id, kind: "page", title: id, icon: null, url: "", parent, rows: 0, picked: true, ...over });
const items = [item("handbook"), item("checklist", "handbook"), item("accounts", "handbook"), item("deep", "checklist"), item("runbooks", null, { kind: "database", rows: 2 }), item("orphan", "not listed")];

describe("the tree of what is shared", () => {
  it("nests pages as Notion does and keeps what has no listed parent at the top", () => {
    const tree = sharedTree(items);
    expect(tree.map((n) => n.item.id)).toEqual(["handbook", "runbooks", "orphan"]);
    expect(tree[0]?.children.map((n) => n.item.id)).toEqual(["checklist", "accounts"]);
    expect(tree[0]?.children[0]?.children.map((n) => n.item.id)).toEqual(["deep"]);
  });

  it("ticks a page with everything under it, and one page alone can be left out", () => {
    const tree = sharedTree(items);
    const handbook = tree[0]!;
    const all = new Set(items.map((i) => i.id));
    const without = toggled(all, handbook.children[1]!);
    expect([...without].sort()).toEqual(["checklist", "deep", "handbook", "orphan", "runbooks"]);
    expect(partly(without, handbook)).toBe(true);
    expect(partly(all, handbook)).toBe(false);
    expect([...toggled(all, handbook)].sort()).toEqual(["orphan", "runbooks"]);
    expect(partly(new Set(["deep"]), handbook)).toBe(true);
  });

  it("counts the pages that would be read, rows of a ticked database included", () => {
    expect(pagesIn(items, new Set(items.map((i) => i.id)))).toBe(7);
    expect(pagesIn(items, new Set(["runbooks"]))).toBe(2);
    expect(pagesIn(items, new Set())).toBe(0);
  });
});
