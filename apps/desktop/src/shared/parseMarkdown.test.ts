import { describe, expect, it } from "vitest";
import { parseInline, parseMarkdown } from "./parseMarkdown";

describe("markdown", () => {
  it("parses bold and inline code without touching other text", () => {
    expect(parseInline("Edit `app.js` **now** please")).toEqual([
      { kind: "text", text: "Edit " },
      { kind: "code", text: "app.js" },
      { kind: "text", text: " " },
      { kind: "strong", text: "now" },
      { kind: "text", text: " please" },
    ]);
  });

  it("reads a link as its label, with brackets in the address, and leaves a task box alone", () => {
    expect(parseInline("See [the `guide`](https://example.com/a_(b)) now")).toEqual([
      { kind: "text", text: "See " },
      { kind: "link", text: "the guide", href: "https://example.com/a_(b)" },
      { kind: "text", text: " now" },
    ]);
    expect(parseInline("`[a](b)` and [ ] (later)")).toEqual([{ kind: "code", text: "[a](b)" }, { kind: "text", text: " and [ ] (later)" }]);
  });

  it("splits paragraphs, lists, rules and code fences", () => {
    const blocks = parseMarkdown("Done.\n\n- one\n- two\n\n---\n```js\nx()\n```\n<b>raw</b>");
    expect(blocks.map((b) => b.kind)).toEqual(["p", "ul", "hr", "code", "p"]);
    expect(blocks[4]).toEqual({ kind: "p", inline: [{ kind: "text", text: "<b>raw</b>" }] });
  });

  it("reads a table with its header and rows", () => {
    const blocks = parseMarkdown("Results:\n\n| Run | Scope | Result |\n|---|---|---|\n| pytest | `tests/orders` | 12 passed |\n| ruff | 3 files |\n\nDone.");
    expect(blocks.map((b) => b.kind)).toEqual(["p", "table", "p"]);
    const table = blocks[1];
    if (table?.kind !== "table") throw new Error("not a table");
    expect(table.head.map((c) => c[0]?.text)).toEqual(["Run", "Scope", "Result"]);
    expect(table.rows).toHaveLength(2);
    expect(table.rows[0]?.[1]).toEqual([{ kind: "code", text: "tests/orders" }]);
    expect(table.rows[1]).toHaveLength(3);
  });

  it("leaves a line with a pipe alone when no divider follows", () => {
    expect(parseMarkdown("a | b\nc").map((b) => b.kind)).toEqual(["p"]);
  });

  it("keeps nested bullets under their parent", () => {
    const list = parseMarkdown("- one\n  - inner\n    - deeper\n- two")[0];
    if (list?.kind !== "ul") throw new Error("not a list");
    expect(list.depths).toEqual([0, 1, 2, 0]);
  });
});

describe("markdown lists and emphasis", () => {
  it("reads emphasis around parentheses instead of printing the asterisks", () => {
    expect(parseInline("Option A *(recommended)* or _later_")).toEqual([
      { kind: "text", text: "Option A " },
      { kind: "em", text: "(recommended)" },
      { kind: "text", text: " or " },
      { kind: "em", text: "later" },
    ]);
    expect(parseInline("snake_case_name and 2 * 3 * 4")).toEqual([{ kind: "text", text: "snake_case_name and 2 * 3 * 4" }]);
  });

  it("numbers an ordered list past its nested bullets", () => {
    const list = parseMarkdown("1. one\n   - inner a\n   - inner b\n   - inner c\n2. two\n3. three")[0];
    if (list?.kind !== "ol") throw new Error("not a list");
    expect(list.marks).toEqual([1, null, null, null, 2, 3]);
  });

  it("keeps the number a list was written with after a break", () => {
    const blocks = parseMarkdown("1. one\n\nSome text.\n\n2. two\n3. three");
    const second = blocks[2];
    if (second?.kind !== "ol") throw new Error("not a list");
    expect(second.marks).toEqual([2, 3]);
  });

  it("turns task boxes into ticks and joins a wrapped item", () => {
    const list = parseMarkdown("- [ ] not yet\n- [x] done\n  and more\n- plain")[0];
    if (list?.kind !== "ul") throw new Error("not a list");
    expect(list.tasks).toEqual([false, true, null]);
    expect(list.items[1]?.[0]?.text).toBe("done and more");
    expect(list.items[0]?.[0]?.text).toBe("not yet");
  });
});
