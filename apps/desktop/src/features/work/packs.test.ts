import type { Finished, RepoInfo } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { afterPack, besidePack, packsOf } from "./packs";

const repo = { path: "/r", name: "r" } as RepoInfo;
const item = (key: string, feature: string | null, at_ms: number, url: string | null = null): Finished => ({ end: null, key, kind: "build", feature, title: feature ?? "Home", ok: true, at_ms, url, detail: "" });

describe("review packs", () => {
  it("groups finished work by feature, newest first, leaving map runs out", () => {
    const items = [item("a", "FEAT-1", 1), item("b", "FEAT-2", 5), item("c", "FEAT-1", 9, "https://h/pull/3"), item("map#x", null, 20)].map((i) => ({ repo, item: i }));
    const packs = packsOf(items, (d) => d.item.key === "a");
    expect(packs.map((p) => [p.feature, p.at_ms, p.keys.length, p.unread, p.url])).toEqual([
      ["FEAT-1", 9, 2, true, "https://h/pull/3"],
      ["FEAT-2", 5, 1, false, null],
    ]);
  });

  it("moves between packs and lands on the next one after approving", () => {
    const packs = packsOf([item("a", "FEAT-1", 3), item("b", "FEAT-2", 2), item("c", "FEAT-3", 1)].map((i) => ({ repo, item: i })), () => true);
    const ids = packs.map((p) => p.id);
    expect(besidePack(packs, ids[0] ?? null, 1)).toBe(ids[1]);
    expect(besidePack(packs, ids[0] ?? null, -1)).toBe(ids[0]);
    expect(besidePack(packs, null, 1)).toBe(ids[0]);
    expect(afterPack(packs, [ids[1] ?? ""])).toBe(ids[2]);
    expect(afterPack(packs, [ids[2] ?? ""])).toBe(ids[1]);
    expect(afterPack(packs, ids)).toBeNull();
  });
});
