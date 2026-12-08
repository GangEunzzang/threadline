import { describe, expect, it } from "vitest";
import { commentsMessage } from "./comments";

describe("commentsMessage", () => {
  it("lists comments by file and line", () => {
    const text = commentsMessage([
      { path: "b.js", line: 3, code: "x()", text: "Rename" },
      { path: "a.js", line: 9, code: " y ", text: "Why?" },
    ]);
    expect(text.indexOf("a.js:9")).toBeLessThan(text.indexOf("b.js:3"));
    expect(text).toContain("`y`");
  });
});
