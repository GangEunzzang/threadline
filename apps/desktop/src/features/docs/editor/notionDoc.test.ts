import { Editor } from "@tiptap/core";
import { afterEach, describe, expect, it } from "vitest";
import { bodyOf, plain, type Block, type Rich } from "../page/notion";
import type { PMNode } from "./markdown";
import { editorExtensions } from "./nodes";
import { fromNotion, toNotion, withChecked } from "./notionDoc";

const rich = (s: string, marks: Record<string, unknown> = {}, link: string | null = null): Rich[] => [{ type: "text", text: { content: s, link: link ? { url: link } : null }, plain_text: s, href: link, annotations: { bold: false, italic: false, strikethrough: false, underline: false, code: false, color: "default", ...marks } }];
const b = (id: string, type: string, body: Record<string, unknown> = {}): Block => ({ id, type, has_children: false, [type]: body }) as Block;

const PAGE: Block[] = [
  b("p1", "paragraph", { rich_text: [...rich("Plain "), ...rich("bold", { bold: true }), ...rich(" and "), ...rich("red", { color: "red" }), ...rich(" with a "), ...rich("link", {}, "https://example.com"), { type: "mention", plain_text: "@Ada", mention: { type: "user", user: { name: "Ada" } }, annotations: {} }], color: "default" }),
  b("h1", "heading_2", { rich_text: rich("Steps"), is_toggleable: false, color: "default" }),
  b("l1", "bulleted_list_item", { rich_text: rich("first"), color: "default", children: [b("l1a", "bulleted_list_item", { rich_text: rich("nested"), color: "default" })] }),
  b("l2", "bulleted_list_item", { rich_text: rich("second"), color: "default" }),
  b("t1", "to_do", { rich_text: rich("box"), checked: true, color: "default" }),
  b("n1", "numbered_list_item", { rich_text: rich("one"), color: "default" }),
  b("q1", "quote", { rich_text: rich("Quoted"), color: "default" }),
  b("c1", "callout", { rich_text: rich("Heads up"), icon: { type: "emoji", emoji: "🚀" }, color: "blue_background" }),
  b("g1", "toggle", { rich_text: rich("More"), color: "default", children: [b("g1a", "paragraph", { rich_text: rich("Inside"), color: "default" })] }),
  b("d1", "divider", {}),
  b("k1", "code", { rich_text: rich("ls -la"), language: "shell", caption: [] }),
  b("i1", "image", { type: "external", external: { url: "https://example.com/a.png" }, caption: rich("A picture") }),
  b("tb", "table", { table_width: 2, has_column_header: true, has_row_header: false, children: [b("r1", "table_row", { cells: [rich("Stage"), rich("Who")] }), b("r2", "table_row", { cells: [rich("Tag"), rich("Ada")] })] }),
  b("cp", "child_page", { title: "Sub-page" }),
  b("bm", "bookmark", { url: "https://example.com/status", caption: [] }),
  b("cl", "column_list", { children: [b("co", "column", { children: [b("cop", "paragraph", { rich_text: rich("In a column"), color: "default" })] })] }),
];

const open: Editor[] = [];
afterEach(() => {
  for (const e of open.splice(0)) e.destroy();
});
function load(blocks: Block[]) {
  const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions({ placeholder: "", heading: "", summary: "", locked: "", kept: "" }, (raw) => raw, true), content: fromNotion(blocks) });
  open.push(editor);
  return editor;
}
const out = (editor: Editor) => toNotion(editor.getJSON() as PMNode);
/** A tree as the service compares it: ids, types and what each block says. */
const shape = (blocks: Block[]): unknown[] =>
  blocks.map((x) => {
    const v = bodyOf(x);
    return [x.id, x.type, v.rich_text ? plain(v.rich_text as Rich[]) : (v.title ?? v.url ?? ""), v.checked ?? null, v.cells ? v.cells.map((c) => plain(c)) : null, shape(v.children ?? [])];
  });
const posOf = (editor: Editor, text: string): number => {
  let found = -1;
  editor.state.doc.descendants((node, pos) => {
    if (found < 0 && node.isText && node.text?.includes(text)) found = pos + (node.text?.indexOf(text) ?? 0);
  });
  return found;
};

describe("a Notion page in the editor", () => {
  it("comes back block for block, with every id, when nothing was touched", () => {
    const editor = load(PAGE);
    const back = out(editor);
    expect(shape(back)).toEqual(shape(PAGE));
    expect(back.find((x) => x.id === "c1")).toMatchObject({ callout: { icon: { type: "emoji", emoji: "🚀" }, color: "blue_background" } });
    expect(back.find((x) => x.id === "k1")).toMatchObject({ code: { language: "shell" } });
    expect(back.find((x) => x.id === "i1")).toMatchObject({ image: { type: "external", external: { url: "https://example.com/a.png" } } });
    expect(back.find((x) => x.id === "tb")).toMatchObject({ table: { table_width: 2, has_column_header: true } });
    expect(back.find((x) => x.id === "cl")).toEqual(PAGE.find((x) => x.id === "cl"));
    const p1 = bodyOf(back[0]!).rich_text as Rich[];
    expect(p1.map((r) => [r.plain_text ?? r.text?.content, r.annotations?.bold ?? false, r.annotations?.color ?? "default", r.text?.link?.url ?? null, r.type])).toEqual([
      ["Plain ", false, "default", null, "text"], ["bold", true, "default", null, "text"], [" and ", false, "default", null, "text"], ["red", false, "red", null, "text"], [" with a ", false, "default", null, "text"], ["link", false, "default", "https://example.com", "text"], ["@Ada", false, "default", null, "mention"],
    ]);
  });

  it("holds what Notion alone can show as blocks that can't be typed into, sub-pages locked", () => {
    const editor = load(PAGE);
    const raws = (editor.getJSON().content ?? []).filter((n) => n.type === "rawBlock").map((n) => [n.attrs?.key, n.attrs?.locked]);
    expect(raws).toEqual([["cp", true], ["bm", false], ["cl", false]]);
    editor.commands.selectAll();
    editor.commands.deleteSelection();
    expect(out(editor).some((x) => x.id === "cp")).toBe(true);
  });

  it("changes only the block that was edited and names new blocks", () => {
    const editor = load(PAGE);
    editor.commands.insertContentAt(posOf(editor, "Inside") + "Inside".length, " the toggle");
    editor.chain().setTextSelection(posOf(editor, "box")).updateAttributes("taskItem", { checked: false }).run();
    const end = editor.state.doc.resolve(posOf(editor, "Quoted")).after(1);
    editor.commands.insertContentAt(end, { type: "paragraph", content: [{ type: "text", text: "Added here" }] });
    const back = out(editor);
    const before = JSON.stringify(shape(PAGE));
    const after = shape(back);
    const added = back.find((x) => plain(bodyOf(x).rich_text as Rich[]) === "Added here");
    expect(added?.id).toMatch(/^new:/);
    expect(back.map((x) => x.id).filter((id) => !id?.startsWith("new:"))).toEqual(PAGE.map((x) => x.id));
    expect(JSON.stringify(after.filter((x) => !(x as string[])[0]?.startsWith("new:")))).toBe(before.replace('"Inside"', '"Inside the toggle"').replace('["t1","to_do","box",true', '["t1","to_do","box",false'));
    const again = out(editor);
    expect(again.find((x) => plain(bodyOf(x).rich_text as Rich[]) === "Added here")?.id).toBe(added?.id);
  });

  it("ticks one to-do in the page's blocks, nested ones too", () => {
    const blocks = [b("a", "toggle", { rich_text: rich("x"), children: [b("t", "to_do", { rich_text: rich("box"), checked: false })] }), b("u", "to_do", { rich_text: rich("other"), checked: false })];
    const next = withChecked(blocks, "t", true);
    expect(bodyOf(bodyOf(next[0]!).children![0]!).checked).toBe(true);
    expect(bodyOf(next[1]!).checked).toBe(false);
    expect(bodyOf(bodyOf(blocks[0]!).children![0]!).checked).toBe(false);
  });
});
