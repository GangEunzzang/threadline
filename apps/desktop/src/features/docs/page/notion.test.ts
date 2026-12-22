import type { NotionCell, NotionDatabase, NotionDoc, NotionRow, NotionView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { boardColumn, headings, lanes, nextSort, notionTree, pageIdOf, pathTo, runs, tint, viewRows, type Block } from "./notion";

const rich = (s: string) => [{ plain_text: s }];
const block = (type: string, text = "", children: Block[] = []): Block => ({ id: `${type}-${text}`, type, [type]: { rich_text: rich(text), children } });

describe("blocks", () => {
  it("gathers neighbouring list items of one kind into one list", () => {
    const out = runs([block("paragraph", "a"), block("bulleted_list_item", "b"), block("bulleted_list_item", "c"), block("numbered_list_item", "1"), block("to_do", "t"), block("to_do", "u"), block("divider")]);
    expect(out.map((r) => (r.kind === "list" ? `${r.type}×${r.items.length}` : r.block.type))).toEqual(["paragraph", "bulleted_list_item×2", "numbered_list_item×1", "to_do×2", "divider"]);
  });

  it("gives every heading an id, nested ones too, and tells repeats apart", () => {
    const inside = block("heading_2", "Steps");
    const blocks = [block("heading_1", "Steps"), block("toggle", "more", [inside]), block("heading_3", "Who & when?")];
    const ids = [...headings(blocks).values()].map((h) => `${h.level}:${h.id}`);
    expect(ids).toEqual(["1:steps", "2:steps-1", "3:who-when"]);
  });

  it("reads Notion's colour names and page links", () => {
    expect(tint("red")).toEqual({ ink: "red" });
    expect(tint("blue_background")).toEqual({ fill: "blue" });
    expect(tint("default")).toEqual({});
    expect(tint("teal")).toEqual({});
    expect(pageIdOf("https://www.notion.so/acme/Order-flow-1f2e3d4c5b6a79881f2e3d4c5b6a7988?pvs=4")).toBe("1f2e3d4c-5b6a-7988-1f2e-3d4c5b6a7988");
    expect(pageIdOf("/1f2e3d4c5b6a79881f2e3d4c5b6a7988")).toBe("1f2e3d4c-5b6a-7988-1f2e-3d4c5b6a7988");
    expect(pageIdOf("https://example.com/1f2e3d4c5b6a79881f2e3d4c5b6a7988")).toBeNull();
    expect(pageIdOf("https://example.com/releases")).toBeNull();
  });
});

const doc = (page: string, title: string, more: Partial<NotionDoc> = {}): NotionDoc => ({ path: `threadline/notion/${page}.md`, page, title, url: "", source: "root", edited: "", synced_ms: 0, hash: "", state: "current", children: [], head: "", icon: null, parent: null, pending_ms: null, pushed_ms: null, push_note: null, force: false, ...more });

describe("the page tree", () => {
  const view: Pick<NotionView, "sources" | "docs" | "databases"> = {
    sources: [{ id: "root", kind: "page", title: "Guide", url: "" }, { id: "ds2", kind: "database", title: "Runbooks", url: "" }],
    docs: [
      doc("root", "Guide", { children: ["sub", "db:dbid"], icon: "📘" }),
      doc("sub", "Rollback", { parent: "root", state: "changed_here" }),
      doc("r2", "Tag", { parent: "db:ds1" }),
      doc("r1", "Notes", { parent: "db:ds1" }),
      doc("x1", "Restart", { parent: "db:ds2", source: "ds2" }),
      doc("lost", "Orphan", { parent: "gone" }),
    ],
    databases: [
      { id: "ds1", database: "dbid", title: "Tasks", icon: null, source: "root", parent: "root", rows: 2 },
      { id: "ds2", database: "dbid2", title: "Runbooks", icon: null, source: "ds2", parent: null, rows: 1 },
    ],
  };

  it("nests sub-pages, databases and their rows under what was picked", () => {
    const tree = notionTree(view);
    const show = (n: (typeof tree)[number]): unknown => (n.children.length ? [n.title, n.children.map(show)] : n.title);
    expect(tree.map(show)).toEqual([["Guide", ["Rollback", ["Tasks", ["Notes", "Tag"]]]], ["Runbooks", ["Restart"]], "Orphan"]);
    expect(tree[0]?.icon).toBe("📘");
    expect(tree[0]?.children[0]?.changed).toBe(true);
    expect(tree[0]?.children[1]?.database).toBe("ds1");
  });

  it("finds the way down to the open page", () => {
    const tree = notionTree(view);
    expect(pathTo(tree, (n) => n.path === "threadline/notion/r2.md")).toEqual(["root", "db:ds1"]);
    expect(pathTo(tree, (n) => n.database === "ds2")).toEqual([]);
    expect(pathTo(tree, () => false)).toBeNull();
  });
});

const cell = (more: Partial<NotionCell>): NotionCell => ({ text: "", tags: [], checked: null, number: null, url: null, ...more });
const row = (title: string, cells: Record<string, NotionCell>): NotionRow => ({ page: title, path: `p/${title}`, title, icon: null, url: "", cells: { Name: cell({ text: title }), ...cells } });
const status = (name: string) => cell({ text: name, tags: [{ name, color: "blue" }] });

describe("a database as a view", () => {
  const db: Pick<NotionDatabase, "rows" | "columns"> = {
    columns: [
      { name: "Name", kind: "title", options: [] },
      { name: "Points", kind: "number", options: [] },
      { name: "Status", kind: "status", options: [{ name: "To do", color: "gray" }, { name: "Doing", color: "blue" }, { name: "Done", color: "green" }] },
      { name: "Owner", kind: "rich_text", options: [] },
    ],
    rows: [
      row("Notes", { Points: cell({ text: "3", number: 3 }), Status: status("Doing"), Owner: cell({ text: "Ada" }) }),
      row("Tag", { Points: cell({ text: "10", number: 10 }), Status: status("To do"), Owner: cell({ text: "Grace" }) }),
      row("Smoke", { Status: status("Done"), Owner: cell({ text: "ada" }) }),
      row("Later", { Points: cell({ text: "1", number: 1 }) }),
    ],
  };
  const titles = (rows: NotionRow[]) => rows.map((r) => r.title);

  it("sorts by number or text, with empty cells last both ways", () => {
    expect(titles(viewRows(db, "", { column: "Points", dir: "asc" }))).toEqual(["Later", "Notes", "Tag", "Smoke"]);
    expect(titles(viewRows(db, "", { column: "Points", dir: "desc" }))).toEqual(["Tag", "Notes", "Later", "Smoke"]);
    expect(titles(viewRows(db, "", { column: "Name", dir: "asc" }))).toEqual(["Later", "Notes", "Smoke", "Tag"]);
    expect(titles(viewRows(db, "", null))).toEqual(["Notes", "Tag", "Smoke", "Later"]);
  });

  it("filters by the words typed, in any column, and by a picked tag", () => {
    expect(titles(viewRows(db, " ADA ", null))).toEqual(["Notes", "Smoke"]);
    expect(titles(viewRows(db, "smo", null))).toEqual(["Smoke"]);
    expect(titles(viewRows(db, "", null, { column: "Status", tag: "Doing" }))).toEqual(["Notes"]);
    expect(viewRows(db, "nothing", null)).toEqual([]);
  });

  it("cycles a column's sort: ascending, descending, off", () => {
    const asc = nextSort(null, "Points");
    expect(asc).toEqual({ column: "Points", dir: "asc" });
    expect(nextSort(asc, "Points")).toEqual({ column: "Points", dir: "desc" });
    expect(nextSort({ column: "Points", dir: "desc" }, "Points")).toBeNull();
    expect(nextSort(asc, "Name")).toEqual({ column: "Name", dir: "asc" });
  });

  it("lays a board out by status in Notion's order, rows without one last", () => {
    const by = boardColumn(db.columns);
    expect(by?.name).toBe("Status");
    const out = lanes(db.rows, by!);
    expect(out.map((l) => [l.name, titles(l.rows)])).toEqual([["To do", ["Tag"]], ["Doing", ["Notes"]], ["Done", ["Smoke"]], ["", ["Later"]]]);
    expect(boardColumn([{ name: "Name", kind: "title", options: [] }])).toBeNull();
  });
});
