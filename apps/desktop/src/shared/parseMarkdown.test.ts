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
});
