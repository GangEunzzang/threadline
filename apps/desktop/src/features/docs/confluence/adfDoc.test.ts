import { describe, expect, it } from "vitest";
import type { PMNode } from "../editor/markdown";
import { parseMarkdown } from "../editor/markdown";
import type { Adf } from "./adf";
import { fromAdf, toAdf } from "./adfDoc";

const t = (text: string, ...marks: NonNullable<Adf["marks"]>): Adf => ({ type: "text", text, ...(marks.length ? { marks } : {}) });
const p = (...content: Adf[]): Adf => ({ type: "paragraph", content });
const doc = (...content: Adf[]): Adf => ({ version: 1, type: "doc", content }) as Adf;
const find = (n: PMNode, type: string): PMNode[] => [...(n.type === type ? [n] : []), ...(n.content ?? []).flatMap((c) => find(c, type))];

describe("a Confluence page in the editor", () => {
  const table: Adf = {
    type: "table",
    attrs: { isNumberColumnEnabled: true, layout: "full-width", localId: "tbl" },
    content: [
      { type: "tableRow", content: [{ type: "tableHeader", attrs: { colspan: 2, colwidth: [120, 200] }, content: [p(t("Owner"))] }, { type: "tableHeader", content: [p(t("State"))] }] },
      { type: "tableRow", content: [{ type: "tableHeader", attrs: { rowspan: 2 }, content: [p(t("Payments"))] }, { type: "tableCell", attrs: { background: "#deebff" }, content: [p(t("Lee"))] }, { type: "tableCell", content: [p(t("Doing"))] }] },
      { type: "tableRow", content: [{ type: "tableCell", attrs: { colspan: 2, background: "#fffae6" }, content: [p(t("Waiting on the sandbox."))] }] },
    ],
  };
  const page = doc(
    { type: "heading", attrs: { level: 2, localId: "h" }, content: [t("Rollout")] },
    { ...p(t("Ask "), { type: "mention", attrs: { id: "acc-lee", text: "@Lee Park" } }, t(" by "), { type: "date", attrs: { timestamp: "1767225600000" } }, t(" "), { type: "status", attrs: { text: "In progress", color: "blue", localId: "s" } }, t(" "), t("bold", { type: "strong" }), t(" "), t("red", { type: "textColor", attrs: { color: "#bf2600" } }), t(" "), t("the plan", { type: "link", attrs: { href: "https://example.com/plan" } })), marks: [{ type: "alignment", attrs: { align: "center" } }] },
    { type: "panel", attrs: { panelType: "warning" }, content: [p(t("Freeze starts Friday."))] },
    { type: "panel", attrs: { panelType: "custom", panelColor: "#eae6ff", panelIconText: "🧪" }, content: [p(t("Experimental."))] },
    { type: "expand", attrs: { title: "Details" }, content: [p(t("Hidden until opened.")), { type: "nestedExpand", attrs: { title: "More" }, content: [p(t("Deeper."))] }] },
    { type: "taskList", attrs: { localId: "tl" }, content: [{ type: "taskItem", attrs: { localId: "a", state: "DONE" }, content: [t("Write the plan")] }, { type: "taskItem", attrs: { localId: "b", state: "TODO" }, content: [t("Ship it")] }, { type: "taskList", attrs: { localId: "tl2" }, content: [{ type: "taskItem", attrs: { localId: "c", state: "TODO" }, content: [t("Tell support")] }] }] },
    { type: "bulletList", content: [{ type: "listItem", content: [p(t("One")), { type: "orderedList", attrs: { order: 3 }, content: [{ type: "listItem", content: [p(t("Inner"))] }] }] }] },
    table,
    { type: "codeBlock", attrs: { language: "bash" }, content: [t("make deploy")] },
    { type: "blockquote", content: [p(t("Ship small."))] },
    { type: "rule" },
    { type: "extension", attrs: { extensionType: "com.atlassian.confluence.macro.core", extensionKey: "roadmap", parameters: { macroParams: { title: { value: "Roadmap" } } } } },
    { type: "layoutSection", content: [{ type: "layoutColumn", attrs: { width: 50 }, content: [p(t("Left"))] }, { type: "layoutColumn", attrs: { width: 50 }, content: [p(t("Right"))] }] },
    { type: "mediaSingle", attrs: { layout: "center" }, content: [{ type: "media", attrs: { id: "f1", type: "file", collection: "c" } }] },
    { type: "decisionList", attrs: { localId: "d" }, content: [{ type: "decisionItem", attrs: { localId: "d1", state: "DECIDED" }, content: [t("Ship behind a flag.")] }] },
  );

  it("goes through the editor and comes back exactly as it was", () => {
    expect(toAdf(fromAdf(page))).toEqual(page);
  });

  it("gives the editor panels, expands, tasks and tables to type in, and keeps what it can't edit whole", () => {
    const pm = fromAdf(page);
    expect(find(pm, "callout").map((c) => c.attrs?.tone)).toEqual(["yellow", "gray"]);
    expect(find(pm, "toggle")).toHaveLength(2);
    expect(find(pm, "taskItem").map((i) => i.attrs?.checked)).toEqual([true, false, false]);
    expect(find(pm, "taskList")).toHaveLength(2);
    expect(find(pm, "tableHeader").map((c) => [c.attrs?.colspan, c.attrs?.rowspan])).toEqual([[2, 1], [1, 1], [1, 2]]);
    expect(find(pm, "inlineRaw").map((r) => r.attrs?.text)).toEqual(["@Lee Park", "2026-01-01", "IN PROGRESS", "red"]);
    const raws = find(pm, "rawBlock").map((r) => [(JSON.parse(String(r.attrs?.raw)) as Adf).type, r.attrs?.locked]);
    expect(raws).toEqual([["extension", true], ["layoutSection", false], ["mediaSingle", false], ["decisionList", false]]);
  });

  it("writes an edit back as Confluence's own nodes and leaves the rest untouched", () => {
    const pm = fromAdf(page);
    const tasks = find(pm, "taskItem");
    tasks[1]!.attrs = { ...tasks[1]!.attrs, checked: true };
    const cell = find(pm, "tableCell")[1]!;
    cell.content = [{ type: "paragraph", content: [{ type: "text", text: "Done", marks: [{ type: "bold" }] }] }];
    const summary = find(pm, "toggleSummary")[0]!;
    summary.content = [{ type: "text", text: "Rollback steps" }];
    pm.content!.push({ type: "callout", attrs: { icon: "💡", tone: null }, content: [{ type: "paragraph", content: [{ type: "text", text: "New note" }] }] });
    pm.content!.push({ type: "taskList", content: [{ type: "taskItem", attrs: { checked: false }, content: [{ type: "paragraph", content: [{ type: "text", text: "A new task" }] }] }] });
    const out = toAdf(pm);
    const kids = out.content ?? [];
    expect(kids[5]?.content?.[1]?.attrs).toEqual({ localId: "b", state: "DONE" });
    expect(kids[7]?.attrs).toEqual(table.attrs);
    expect(kids[7]?.content?.[1]?.content?.[2]).toEqual({ type: "tableCell", content: [p(t("Done", { type: "strong" }))] });
    expect(kids[7]?.content?.[2]?.content?.[0]?.attrs).toEqual({ colspan: 2, background: "#fffae6" });
    expect(kids[4]?.attrs).toEqual({ title: "Rollback steps" });
    expect(kids[4]?.content?.[1]?.type).toBe("nestedExpand");
    expect(kids[11]).toEqual(page.content?.[11]);
    expect(kids.at(-2)).toEqual({ type: "panel", attrs: { panelType: "info" }, content: [p(t("New note"))] });
    const made = kids.at(-1);
    expect(made?.type).toBe("taskList");
    expect(typeof made?.attrs?.localId).toBe("string");
    expect(made?.content?.[0]?.attrs?.state).toBe("TODO");
  });

  it("turns a repository doc into a page: Markdown through the editor's document to Confluence's nodes", () => {
    const parsed = parseMarkdown("# Order flow\n\nPaid, then **shipped**.\n\n- [x] Take payment\n- [ ] Pack\n\n| Step | Owner |\n| --- | --- |\n| Pay | Dana |\n\n```ts\nconst a = 1;\n```\n");
    const out = toAdf(parsed!.doc);
    expect((out.content ?? []).map((n) => n.type)).toEqual(["heading", "paragraph", "taskList", "table", "codeBlock"]);
    expect(out.content?.[2]?.content?.map((i) => i.attrs?.state)).toEqual(["DONE", "TODO"]);
    expect(out.content?.[3]?.content?.[0]?.content?.[0]?.type).toBe("tableHeader");
    expect(out.content?.[4]).toEqual({ type: "codeBlock", attrs: { language: "ts" }, content: [t("const a = 1;")] });
  });
});
