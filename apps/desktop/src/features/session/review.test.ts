import { describe, expect, it } from "vitest";
import { partPatch, splitPatch } from "./commitModel";
import { buildRows, fileModel, fileTree, nextStart, type RowsInput } from "./reviewModel";

const full = [
  "diff --git a/src/cart.ts b/src/cart.ts",
  "index 1..2 100644",
  "--- a/src/cart.ts",
  "+++ b/src/cart.ts",
  "@@ -1,12 +1,12 @@",
  ...Array.from({ length: 5 }, (_, i) => ` const a${i} = ${i};`),
  "-const total = 1;",
  "+const total = 2;",
  ...Array.from({ length: 6 }, (_, i) => ` const b${i} = ${i};`),
].join("\n") + "\n";

const input = (over: Partial<RowsInput> = {}): RowsInput => ({
  files: ["src/cart.ts"],
  states: new Map([["src/cart.ts", fileModel(full, "src/cart.ts")]]),
  split: false,
  fold: true,
  expanded: new Set(),
  collapsed: new Set(),
  comments: [],
  editing: null,
  ...over,
});

describe("review rows", () => {
  it("folds unchanged lines around changes and colours code", () => {
    const { rows, changeStarts, fileStarts } = buildRows(input());
    expect(rows[0]).toMatchObject({ type: "file", path: "src/cart.ts" });
    expect(rows.filter((r) => r.type === "fold").map((r) => r.type === "fold" && r.count)).toEqual([2, 3]);
    expect(rows.filter((r) => r.type === "line")).toHaveLength(2 + 3 + 3);
    expect(fileStarts).toEqual([0]);
    expect(changeStarts).toHaveLength(1);
    const del = rows.find((r) => r.type === "line" && r.cell.kind === "del");
    expect(del?.type === "line" && del.cell.parts?.some((p) => p.scopes.includes("keyword"))).toBe(true);
  });

  it("opens a fold, hides nothing when folding is off, and collapses viewed files", () => {
    const folded = buildRows(input()).rows.find((r) => r.type === "fold");
    const id = folded?.type === "fold" ? folded.id : "";
    expect(buildRows(input({ expanded: new Set([id]) })).rows.filter((r) => r.type === "fold")).toHaveLength(1);
    expect(buildRows(input({ fold: false })).rows.filter((r) => r.type === "line")).toHaveLength(13);
    expect(buildRows(input({ collapsed: new Set(["src/cart.ts"]) })).rows).toHaveLength(1);
  });

  it("pairs removed and added lines side by side and keeps comments on both sides", () => {
    const comments = [
      { path: "src/cart.ts", line: 6, code: "const total = 1;", text: "why?", side: "old" as const },
      { path: "src/cart.ts", line: 6, code: "const total = 2;", text: "ok", side: "new" as const },
    ];
    const { rows } = buildRows(input({ split: true, comments }));
    const pair = rows.find((r) => r.type === "pair" && r.changeStart);
    expect(pair?.type === "pair" && [pair.left?.kind, pair.right?.kind]).toEqual(["del", "add"]);
    expect(rows.filter((r) => r.type === "comment").map((r) => r.type === "comment" && r.side)).toEqual(["old", "new"]);
    const unified = buildRows(input({ comments }));
    expect(unified.rows.filter((r) => r.type === "comment")).toHaveLength(2);
  });

  it("puts agent notes under their line in both layouts", () => {
    const notes = [{ path: "src/cart.ts", line: 6, text: "Rounds once" }, { path: "other.ts", line: 6, text: "elsewhere" }];
    for (const split of [false, true]) {
      const { rows } = buildRows(input({ split, notes }));
      const at = rows.findIndex((r) => r.type === "agentNote");
      expect(rows.filter((r) => r.type === "agentNote")).toHaveLength(1);
      const before = rows[at - 1];
      expect(before?.type === "line" ? before.newNo : before?.type === "pair" ? before.right?.no : null).toBe(6);
    }
  });

  it("shows changed images for comparing", () => {
    const states = new Map([["web/logo.png", fileModel("Binary files a/web/logo.png and b/web/logo.png differ\n", "web/logo.png")]]);
    expect(buildRows(input({ files: ["web/logo.png"], states })).rows.map((r) => r.type)).toEqual(["file", "image"]);
  });

  it("shows loading and binary files as notes", () => {
    const states = new Map([["a.bin", fileModel("Binary files a/a.bin and b/a.bin differ\n", "a.bin")]]);
    expect(buildRows(input({ files: ["a.bin", "b.ts"], states })).rows.map((r) => r.type === "note" && r.note)).toEqual([false, "binary", false, "loading"]);
  });

  it("orders files by folder and steps between starts", () => {
    expect(fileTree(["web/b.ts", "README.md", "api/x.py", "web/a.ts"]).map((g) => [g.dir, g.files.map((f) => f.name)])).toEqual([
      ["", ["README.md"]],
      ["api", ["x.py"]],
      ["web", ["a.ts", "b.ts"]],
    ]);
    expect(nextStart([0, 10, 20], 10, 1)).toBe(20);
    expect(nextStart([0, 10, 20], 10, -1)).toBe(0);
    expect(nextStart([0, 10, 20], 20, 1)).toBeNull();
  });
});

describe("commit parts", () => {
  it("cuts a patch into parts and rebuilds a one-part patch", () => {
    const patch = ["diff --git a/a b/a", "--- a/a", "+++ b/a", "@@ -1 +1 @@ top", "-x", "+y", "@@ -9 +9 @@", "-p", "+q", "\\ No newline at end of file"].join("\n");
    const split = splitPatch(patch);
    expect(split.hunks.map((h) => h.title)).toEqual(["top", "Line 9"]);
    expect(split.hunks[1]?.lines).toEqual(["-p", "+q"]);
    expect(partPatch(split, 1)).toBe("diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -9 +9 @@\n-p\n+q\n\\ No newline at end of file\n");
    expect(partPatch(split, 5)).toBeNull();
  });
});
