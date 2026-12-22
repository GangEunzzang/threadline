import { Editor } from "@tiptap/core";
import { afterEach, describe, expect, it } from "vitest";
import { blockMd, parseMarkdown, serializeMarkdown, snapshot, toggleTask, type Parsed, type PMNode } from "./markdown";
import { contentHash, relativeLink } from "./drafts";
import { editorExtensions } from "./nodes";

const SAMPLE = `---
title: Orders
owner: "ada"
---

# Orders   

Intro with **bold**, _italic_, ~~gone~~, \`code\` and a [link](https://example.com/a "t").
A second line of the same paragraph.

Setext heading
--------------

* star bullet
* another
    * four-space nested

1) first
2) second

- [x] done
- [ ] open

> A plain quote
> over two lines.

> [!WARNING]
> Careful.

<details>
<summary>More</summary>

Inside the toggle.

</details>

| Left | Right |
|:-----|------:|
| a    |     b |

\`\`\`ts
const x = 1;
\`\`\`

    indented code

![diagram](./img/flow.png)

<!-- threadline:generated:start · edits between these markers are replaced -->
## Routes

| Method | Path |
|---|---|
| GET | /orders |
<!-- threadline:generated:end -->

<div align="center">raw html</div>

Text with an inline ![icon](a.png) image.

[ref]: https://example.com/ref

Last paragraph without a newline at the end`;

const open: Editor[] = [];
afterEach(() => {
  for (const e of open.splice(0)) e.destroy();
});

function load(source: string): { parsed: Parsed; editor: Editor } {
  const parsed = parseMarkdown(source);
  if (!parsed) throw new Error("not editable");
  const editor = new Editor({ element: document.createElement("div"), extensions: editorExtensions({ placeholder: "", heading: "", summary: "", locked: "", kept: "" }, (raw) => raw), content: parsed.doc });
  open.push(editor);
  snapshot(parsed, editor.getJSON() as PMNode);
  return { parsed, editor };
}

const save = (l: { parsed: Parsed; editor: Editor }) => serializeMarkdown(l.editor.getJSON() as PMNode, l.parsed);
const posOf = (editor: Editor, text: string): number => {
  let found = -1;
  editor.state.doc.descendants((node, pos) => {
    if (found < 0 && node.isText && node.text?.includes(text)) found = pos + (node.text?.indexOf(text) ?? 0);
  });
  if (found < 0) throw new Error(`no "${text}"`);
  return found;
};
/** The lines that differ between two texts, as `-old` and `+new`. */
function changed(before: string, after: string): string[] {
  const a = before.split("\n");
  const b = after.split("\n");
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  return [...a.slice(head, a.length - tail).map((l) => `-${l}`), ...b.slice(head, b.length - tail).map((l) => `+${l}`)];
}

describe("a Markdown file in the editor", () => {
  it("is written back byte for byte when nothing was touched", () => {
    const l = load(SAMPLE);
    expect(save(l)).toBe(SAMPLE);
    expect(save(load("\n\nLeading blank lines.\n\n\n\nAnd three between.\n\n\n"))).toBe("\n\nLeading blank lines.\n\n\n\nAnd three between.\n\n\n");
    const crlf = "# Title\r\n\r\nWindows line ends.\r\n";
    expect(save(load(crlf))).toBe(crlf);
    expect(save(load(""))).toBe("");
  });

  it("holds every block type as a block of its own kind", () => {
    const { editor } = load(SAMPLE);
    const kinds = (editor.getJSON().content ?? []).map((n) => n.type);
    expect(kinds).toEqual(["heading", "paragraph", "heading", "bulletList", "orderedList", "taskList", "blockquote", "callout", "toggle", "table", "codeBlock", "codeBlock", "image", "rawBlock", "rawBlock", "rawBlock", "rawBlock", "paragraph"]);
    const locked = (editor.getJSON().content ?? []).filter((n) => n.type === "rawBlock").map((n) => n.attrs?.locked);
    expect(locked).toEqual([true, false, false, false]);
  });

  it("changes only the paragraph that was edited", () => {
    const l = load(SAMPLE);
    const at = posOf(l.editor, "A second line");
    l.editor.commands.insertContentAt(at, "Edited: ");
    expect(changed(SAMPLE, save(l))).toEqual([
      "-Intro with **bold**, _italic_, ~~gone~~, `code` and a [link](https://example.com/a \"t\").",
      "-A second line of the same paragraph.",
      "+Intro with **bold**, *italic*, ~~gone~~, `code` and a [link](https://example.com/a \"t\"). Edited: A second line of the same paragraph.",
    ]);
  });

  it("ticks a to-do, adds a block and deletes one without touching the rest", () => {
    const l = load(SAMPLE);
    const open = posOf(l.editor, "open");
    l.editor.chain().setTextSelection(open).updateAttributes("taskItem", { checked: true }).run();
    expect(changed(SAMPLE, save(l))).toEqual(["-- [ ] open", "+- [x] open"]);

    const added = load(SAMPLE);
    const end = posOf(added.editor, "over two lines.") + "over two lines.".length;
    const after = added.editor.state.doc.resolve(end).after(1);
    added.editor.commands.insertContentAt(after, { type: "paragraph", content: [{ type: "text", text: "A new *note* with_under_score and 1 < 2." }] });
    expect(changed(SAMPLE, save(added))).toEqual(["+A new \\*note\\* with_under_score and 1 < 2.", "+"]);

    const cut = load(SAMPLE);
    const start = cut.editor.state.doc.resolve(posOf(cut.editor, "A plain quote")).before(1);
    cut.editor.commands.deleteRange({ from: start, to: cut.editor.state.doc.resolve(start + 1).after(1) });
    expect(changed(SAMPLE, save(cut))).toEqual(["-> A plain quote", "-> over two lines.", "-"]);
  });

  it("moves a block with its own text and never drops a generated section", () => {
    const l = load("# A\n\nfirst *para*\n\nsecond   para\n");
    const from = l.editor.state.doc.resolve(posOf(l.editor, "second")).before(1);
    const node = l.editor.state.doc.nodeAt(from)!;
    l.editor.view.dispatch(l.editor.state.tr.delete(from, from + node.nodeSize).insert(l.editor.state.doc.resolve(posOf(l.editor, "first")).before(1), node));
    expect(save(l)).toBe("# A\n\nsecond   para\n\nfirst *para*\n");

    const g = load(SAMPLE);
    const before = g.editor.getJSON();
    g.editor.commands.selectAll();
    g.editor.commands.deleteSelection();
    expect(g.editor.getJSON()).toEqual(before);
    expect(save(g)).toBe(SAMPLE);
  });

  it("writes new blocks as plain Markdown", () => {
    const md = (node: PMNode) => blockMd(node);
    const p = (text: string): PMNode => ({ type: "paragraph", content: [{ type: "text", text }] });
    expect(md({ type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Title" }] })).toBe("## Title");
    expect(md(p("# not a heading"))).toBe("\\# not a heading");
    expect(md({ type: "taskList", content: [{ type: "taskItem", attrs: { checked: true }, content: [p("a")] }, { type: "taskItem", attrs: { checked: false }, content: [p("b"), { type: "bulletList", content: [{ type: "listItem", content: [p("c")] }] }] }] })).toBe("- [x] a\n- [ ] b\n  - c");
    expect(md({ type: "orderedList", attrs: { start: 3 }, content: [{ type: "listItem", content: [p("x"), { type: "codeBlock", attrs: { language: "sh" }, content: [{ type: "text", text: "ls" }] }] }, { type: "listItem", content: [p("y")] }] })).toBe("3. x\n\n   ```sh\n   ls\n   ```\n4. y");
    expect(md({ type: "callout", attrs: { icon: "💡", alert: null }, content: [p("Idea"), p("More")] })).toBe("> 💡 Idea\n>\n> More");
    expect(md({ type: "callout", attrs: { icon: "⚠️", alert: "warning" }, content: [p("Careful")] })).toBe("> [!WARNING]\n> Careful");
    expect(md({ type: "toggle", content: [{ type: "toggleSummary", content: [{ type: "text", text: "Why" }] }, p("Because")] })).toBe("<details>\n<summary>Why</summary>\n\nBecause\n\n</details>");
    expect(md({ type: "table", attrs: { aligns: ["", "right"] }, content: [{ type: "tableRow", content: [{ type: "tableHeader", content: [p("a|b")] }, { type: "tableHeader", content: [p("n")] }] }, { type: "tableRow", content: [{ type: "tableCell", content: [p("1")] }, { type: "tableCell", content: [p("2")] }] }] })).toBe("| a\\|b | n |\n| --- | ---: |\n| 1 | 2 |");
    expect(md({ type: "paragraph", content: [{ type: "text", text: " spaced ", marks: [{ type: "bold" }] }, { type: "text", text: "x`y", marks: [{ type: "code" }] }, { type: "hardBreak" }, { type: "text", text: "go", marks: [{ type: "link", attrs: { href: "docs/a b.md" } }] }] })).toBe(" **spaced** `` x`y ``\\\n[go](<docs/a b.md>)");
    expect(md({ type: "image", attrs: { src: "a.png", alt: "A", title: null } })).toBe("![A](a.png)");
  });

  it("round-trips what it writes", () => {
    const source = "# T\n\n- [x] a\n- [ ] b\n  - c\n\n> 💡 Idea\n>\n> More\n\n<details>\n<summary>Why</summary>\n\nBecause\n\n</details>\n\n| a | n |\n| --- | ---: |\n| 1 | 2 |\n";
    const l = load(source);
    const fresh = (l.editor.getJSON().content ?? []).map((n) => blockMd(n as PMNode)).filter(Boolean).join("\n\n");
    expect(`${fresh}\n`).toBe(source);
  });
});

describe("ticking a to-do in the file", () => {
  it("flips the one box asked for and skips boxes inside code", () => {
    const source = "- [ ] a\n\n```md\n- [ ] not a box\n```\n\n> - [x] quoted\n\n1. [ ] numbered\n";
    expect(toggleTask(source, 0)).toBe(source.replace("- [ ] a", "- [x] a"));
    expect(toggleTask(source, 1)).toBe(source.replace("> - [x] quoted", "> - [ ] quoted"));
    expect(toggleTask(source, 2)).toBe(source.replace("1. [ ] numbered", "1. [x] numbered"));
    expect(toggleTask(source, 3)).toBeNull();
  });
});

describe("saving", () => {
  it("hashes a doc the way the service does and links docs by relative path", () => {
    expect(contentHash("a")).toBe("af63dc4c8601ec8c");
    expect(contentHash("a\n")).not.toBe(contentHash("a"));
    expect(relativeLink("docs/guide/returns.md", "docs/checkout.md")).toBe("../checkout.md");
    expect(relativeLink("README.md", "docs/checkout.md")).toBe("./docs/checkout.md");
    expect(relativeLink("docs/a.md", "docs/b.md")).toBe("./b.md");
  });
});
