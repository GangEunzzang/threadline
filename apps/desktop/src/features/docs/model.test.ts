import type { PendingDocChange } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { buildTree, changeKey, countChanges, diffBlocks, openChanges, resolveLink, uniqueSlugger } from "./model";

describe("buildTree", () => {
  it("puts root docs first with README on top, then folders", () => {
    const tree = buildTree([
      { path: "docs/z.md", title: "Z", changed_ms: null },
      { path: "CONTRIBUTING.md", title: "Contributing", changed_ms: null },
      { path: "docs/guide/a.md", title: "A", changed_ms: null },
      { path: "README.md", title: "Shop", changed_ms: null },
    ]);
    expect(tree.map((n) => n.name)).toEqual(["README.md", "CONTRIBUTING.md", "docs"]);
    const docs = tree[2];
    expect(docs?.kind === "folder" && docs.children.map((n) => n.name)).toEqual(["z.md", "guide"]);
  });
});

describe("resolveLink", () => {
  it("resolves links between docs, anchors, files and outside links", () => {
    expect(resolveLink("docs/guide/a.md", "../b.md#Install")).toEqual({ kind: "doc", path: "docs/b.md", anchor: "Install" });
    expect(resolveLink("docs/a.md", "./img/x%20y.png")).toEqual({ kind: "file", path: "docs/img/x y.png" });
    expect(resolveLink("docs/a.md", "/README.md")).toEqual({ kind: "doc", path: "README.md", anchor: null });
    expect(resolveLink("docs/a.md", "#setup")).toEqual({ kind: "anchor", id: "setup" });
    expect(resolveLink("README.md", "https://example.com")).toEqual({ kind: "external", url: "https://example.com" });
    expect(resolveLink("README.md", "mailto:a@b.c")).toEqual({ kind: "external", url: "mailto:a@b.c" });
    expect(resolveLink("README.md", "../../etc/passwd")).toEqual({ kind: "outside" });
  });
});

describe("uniqueSlugger", () => {
  it("makes GitHub-style ids and numbers repeats", () => {
    const slug = uniqueSlugger();
    expect(slug("Install & run!")).toBe("install--run");
    expect(slug("설치 방법")).toBe("설치-방법");
    expect(slug("Install & run!")).toBe("install--run-1");
  });
});

describe("diffBlocks", () => {
  it("keeps unchanged blocks and shows removals before additions", () => {
    const diff = diffBlocks("# Guide\n\nRun it.\n\n## More\n\nText\n", "# Guide\n\nRun it with --fast.\n\n## More\n\nText\n\n- new item\n");
    expect(diff).toEqual([
      { kind: "same", raw: "# Guide" },
      { kind: "remove", raw: "Run it." },
      { kind: "add", raw: "Run it with --fast." },
      { kind: "same", raw: "## More" },
      { kind: "same", raw: "Text" },
      { kind: "add", raw: "- new item" },
    ]);
    expect(countChanges(diff)).toEqual({ added: 2, removed: 1 });
  });

  it("shows a new doc as all additions", () => {
    expect(diffBlocks("", "# New\n\nHello").map((d) => d.kind)).toEqual(["add", "add"]);
  });
});

describe("openChanges", () => {
  it("leaves out dismissed changes and filters by doc", () => {
    const p = (path: string, dismissed: boolean): PendingDocChange => ({ feature: "FEAT-1", feature_title: "T", change: { path, reason: "", before: "", after: "x" }, dismissed, at_ms: 1 });
    const list = [p("a.md", false), p("b.md", true), p("c.md", false)];
    expect(openChanges(list).map((x) => x.change.path)).toEqual(["a.md", "c.md"]);
    expect(openChanges(list, "c.md").map(changeKey)).toEqual(["FEAT-1:c.md"]);
  });
});
