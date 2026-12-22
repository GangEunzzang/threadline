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
