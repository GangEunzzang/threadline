import type { DocEntry, PendingDocChange } from "@threadline/api-client";
import { Lexer, type Tokens } from "marked";
import { describe, expect, it } from "vitest";
import headingIds from "../../../../../crates/tl-core/src/fixtures/heading_ids.json";
import { docCounts, movedAnchor, scoredDocs, partOf, band, buildTree, lineDiff, byKind, byPurpose, draftArea, changeKey, countChanges, diffBlocks, docBody, filterDocs, withTitle, navPaths, openChanges, resolveLink, uniqueSlugger, findHeading, headingId, gapGroups } from "./model";

const doc = (path: string, title: string, more: Partial<DocEntry> = {}): DocEntry => ({ path, title, changed_ms: null, kind: "guide", summary: "", areas: [], screens: [], features: [], refs: [], stale: null, dup_of: null, placed: "rules", obsolete: false, purpose: null, purpose_reason: "", purpose_placed: "rules", stale_pins: 0, generated: false, ...more });

describe("buildTree", () => {
  it("puts root docs first with README on top, then folders", () => {
    const tree = buildTree([
      doc("docs/z.md", "Z"),
      doc("CONTRIBUTING.md", "Contributing"),
      doc("docs/guide/a.md", "A"),
      doc("README.md", "Shop"),
    ]);
    expect(tree.map((n) => n.name)).toEqual(["README.md", "CONTRIBUTING.md", "docs"]);
    const docs = tree[2];
    expect(docs?.kind === "folder" && docs.children.map((n) => n.name)).toEqual(["a.md", "z.md"]);
  });

  it("shows a folder that holds one doc as that doc, below the top level", () => {
    const tree = buildTree([doc(".claude/skills/review/SKILL.md", "Review"), doc(".claude/skills/ship/SKILL.md", "Ship"), doc(".claude/skills/ship/notes/a.md", "A"), doc(".claude/skills/ship/notes/b.md", "B"), doc("guides/only.md", "Only")]);
    const skills = tree.find((n) => n.name === ".claude/skills");
    expect(skills?.kind === "folder" && skills.children.map((n) => (n.kind === "doc" ? n.doc.title : `${n.name}/`))).toEqual(["Review", "ship/"]);
    expect(tree.find((n) => n.name === "guides")?.kind).toBe("folder");
  });
});

describe("resolveLink", () => {
  it("resolves links between docs, anchors, files and outside links", () => {
    expect(resolveLink("docs/guide/a.md", "../b.md#Install")).toEqual({ kind: "doc", path: "docs/b.md", anchor: "Install" });
    expect(resolveLink("docs/a.md", "./img/x%20y.png")).toEqual({ kind: "file", path: "docs/img/x y.png", line: 1 });
    expect(resolveLink("threadline/wiki/orders.md", "../../app/orders/router.py#L12")).toEqual({ kind: "file", path: "app/orders/router.py", line: 12 });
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
    expect(slug("install--run-1")).toBe("install--run-1-1");
  });

  it("gives every heading shape the id the docs check expects", () => {
    const cases = headingIds as [string, string][];
    expect(cases.length).toBeGreaterThan(30);
    for (const [heading, id] of cases) {
      const tok = Lexer.lex(`## ${heading}\n\n[ref]: https://example.com\n`)[0] as Tokens.Heading;
      expect(headingId(tok), heading).toBe(id);
    }
  });
});

describe("findHeading", () => {
  const ids = ["1-error-code-규칙", "12-naming-rules", "setup", "whats-new", "faq", "faq-1"];
  it("finds the heading a link means, however its renderer wrote the id", () => {
    expect(findHeading(ids, "1-error-code-규칙")).toBe("1-error-code-규칙");
    expect(findHeading(ids, "1-error-code-%EA%B7%9C%EC%B9%99")).toBe("1-error-code-규칙");
    expect(findHeading(ids, "error-code-규칙")).toBe("1-error-code-규칙");
    expect(findHeading(ids, "_1-2-naming-rules")).toBe("12-naming-rules");
    expect(findHeading(ids, "Setup")).toBe("setup");
    expect(findHeading(ids, "what-s-new")).toBe("whats-new");
    expect(findHeading(ids, "faq-1")).toBe("faq-1");
    expect(findHeading(ids, "missing")).toBeNull();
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

describe("byKind", () => {
  const docs = [
    doc("README.md", "Shop"),
    doc("docs/settings.md", "Settings", { areas: ["Settings"] }),
    doc("docs/budget.md", "Budget", { areas: ["Budget"], stale: { files: ["src/budget.tsx"], commits: 2 } }),
    doc("docs/api.md", "API", { kind: "reference" }),
    doc("LICENSE.md", "License", { kind: "meta" }),
    doc("notes.md", "Notes", { placed: "guess" }),
  ];

  it("puts unsorted docs first, then kinds in order split by area, and hides repo meta", () => {
    const groups = byKind(docs, false);
    expect(groups.map((g) => [g.key, g.docs.length])).toEqual([["unsorted", 1], ["guide", 3], ["reference", 1]]);
    expect(groups[1]?.blocks.map((b) => [b.area, b.docs.map((d) => d.title)])).toEqual([["Budget", ["Budget"]], ["Settings", ["Settings"]], [null, ["Shop"]]]);
    expect(byKind(docs, true).map((g) => g.key)).toContain("meta");
  });

  it("keeps obsolete docs apart at the end", () => {
    const groups = byKind([...docs, doc("docs/old.md", "Old", { obsolete: true, placed: "guess" })], false);
    expect(groups.map((g) => [g.key, g.docs.length])).toEqual([["unsorted", 1], ["guide", 3], ["reference", 1], ["obsolete", 1]]);
  });

  it("filters to stale, unsorted and duplicate docs", () => {
    expect(filterDocs(docs, "stale").map((d) => d.path)).toEqual(["docs/budget.md"]);
    expect(filterDocs(docs, "unsorted").map((d) => d.path)).toEqual(["notes.md"]);
    expect(filterDocs(docs, "dup")).toEqual([]);
    expect([...navPaths([{ label: "A", path: "a.md", items: [] }, { label: "G", path: null, items: [{ label: "B", path: "b.md", items: [] }] }])]).toEqual(["a.md", "b.md"]);
  });
});

describe("docBody", () => {
  it("drops front matter and MDX imports but keeps code", () => {
    const src = "---\ntitle: FAQ\ndescription: x\n---\nimport { Tabs } from '@astrojs/starlight/components';\n\n# FAQ\n\n```ts\nimport x from 'y';\n```\nexport const meta = { a: 1 };\n";
    expect(docBody(src)).toBe("\n# FAQ\n\n```ts\nimport x from 'y';\n```\n");
    expect(docBody("# Plain\n---\nafter")).toBe("# Plain\n---\nafter");
    expect(docBody("{/* prettier-ignore */} Go to **Settings**.\n    | A | B |\n    | - | - |")).toBe("Go to **Settings**.\n| A | B |\n| - | - |");
    expect(docBody("<Steps>\n  <Step>\n    Go to **Settings**.\n  </Step>\n</Steps>").trim()).toBe("Go to **Settings**.");
    expect(withTitle("Body", "Profile")).toBe("# Profile\n\nBody");
    expect(withTitle("# Own\nBody", "Profile")).toBe("# Own\nBody");
  });
});

describe("byPurpose", () => {
  it("groups docs by what readers come for, split by area, with the rest last", () => {
    const groups = byPurpose([
      doc("docs/b.md", "B", { purpose: "how_to", areas: ["Checkout"] }),
      doc("docs/a.md", "A", { purpose: "how_to" }),
      doc("docs/concepts.md", "Concepts", { purpose: "explanation" }),
      doc("CHANGELOG.md", "Changelog", { kind: "changelog" }),
      doc("docs/old.md", "Old", { purpose: "tutorial", obsolete: true }),
    ]);
    expect(groups.map((g) => [g.key, g.docs.length])).toEqual([["how_to", 2], ["explanation", 1], ["other", 1]]);
    expect(groups[0]?.blocks.map((b) => b.area)).toEqual(["Checkout", null]);
  });

  it("bands scores and reads area draft markers", () => {
    expect([band(92), band(64), band(12)]).toEqual(["ok", "you", "bad"]);
    expect(draftArea("area:Checkout")).toBe("Checkout");
    expect(draftArea("docs/a.md")).toBeNull();
  });
});

describe("lineDiff", () => {
  it("lines up kept, removed and added lines, removals first", () => {
    expect(lineDiff("a\nb\nc", "a\nB\nc").map((l) => `${l.kind}:${l.text}`)).toEqual(["same:a", "remove:b", "add:B", "same:c"]);
  });
});

describe("docCounts", () => {
  it("counts once, from one list", () => {
    const docs = [doc("a.md", "A", { placed: "guess" }), doc("b.md", "B", { placed: "guess", obsolete: true }), doc("c.md", "C", { dup_of: "a.md", stale_pins: 2 })];
    const counts = docCounts(docs);
    expect(counts).toMatchObject({ total: 3, unsorted: 1, dup: 1, pins: 2 });
    expect(filterDocs(docs, "unsorted")).toHaveLength(counts.unsorted);
    expect(byKind(docs, true).find((g) => g.key === "unsorted")?.docs).toHaveLength(counts.unsorted);
  });
});

describe("partOf", () => {
  it("names the page a part belongs to", () => {
    expect(partOf("threadline/reference/api/orders.md")).toBe("threadline/reference/api.md");
    expect(partOf("threadline/reference/api.md")).toBeNull();
    expect(partOf("docs/api/orders.md")).toBeNull();
  });
});

describe("buildTree", () => {
  it("reads a chain of single folders as one row", () => {
    const tree = buildTree([doc("a/b/c/one.md", "One"), doc("a/b/c/two.md", "Two"), doc("README.md", "Readme")]);
    expect(tree.map((n) => n.name)).toEqual(["README.md", "a/b/c"]);
  });
});

describe("docs health counts", () => {
  it("reads how many docs are scored from the score itself", () => {
    const parts = [{ part: "coverage" as const, points: 7, weight: 40, bad: 58, of: 70 }, { part: "freshness" as const, points: 24, weight: 25, bad: 7, of: 143 }];
    expect(scoredDocs({ score: 76, parts, areas: [], broken: [], orphans: [], source: "domains" })).toBe(143);
  });
});

describe("movedAnchor", () => {
  const index = "# Database\n\n- [orders](database/sales.md#orders)\n- [order_items](database/sales.md#order_items)\n- [staging](database/sales.md)\n";
  it("finds the part a heading of a split page moved to", () => {
    expect(movedAnchor(index, "threadline/reference/database.md", "orders")).toEqual({ path: "threadline/reference/database/sales.md", anchor: "orders" });
    expect(movedAnchor(index, "threadline/reference/database.md", "order_items")).toEqual({ path: "threadline/reference/database/sales.md", anchor: "order_items" });
  });
  it("is null when nothing on the page links to that heading", () => {
    expect(movedAnchor(index, "threadline/reference/database.md", "users")).toBeNull();
    expect(movedAnchor("See [below](#orders).", "docs/a.md", "orders")).toBeNull();
  });
});

describe("gapGroups", () => {
  it("groups areas by what they lack, worst first, and keeps a stale doc in its own group", () => {
    const area = (name: string, score: number, kinds: string[]) => ({ name, score, gaps: kinds.map((kind) => ({ kind, docs: kind === "stale" ? ["docs/a.md"] : [] })) }) as unknown as Parameters<typeof gapGroups>[0][number];
    const groups = gapGroups([
      area("Billing", 40, ["no_overview", "no_how_to"]),
      area("Orders", 20, ["no_overview", "no_how_to", "stale"]),
      area("Search", 0, ["no_docs"]),
      area("Users", 70, ["no_how_to"]),
      area("Auth", 30, ["no_overview", "no_how_to"]),
    ]);
    expect(groups.map((g) => [g.id, g.areas.map((a) => a.name)])).toEqual([
      ["no_docs", ["Search"]],
      ["no_overview+no_how_to", ["Orders", "Auth", "Billing"]],
      ["no_how_to", ["Users"]],
      ["stale", ["Orders"]],
    ]);
  });
});
