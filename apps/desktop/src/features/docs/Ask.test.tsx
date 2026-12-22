import { describe, expect, it } from "vitest";
import { place, withCitations } from "./Ask";

describe("withCitations", () => {
  it("turns the numbers that name a passage into citations and leaves the rest as text", () => {
    const parts = withCitations("Up to 50 [1]. By status [2, 3][1]. See [9] and items[0].", new Set([1, 2, 3]), (n) => `<${n}>`);
    expect(parts.join("")).toBe("Up to 50 <1>. By status <2><3><1>. See [9] and items[0].");
  });
});

describe("place", () => {
  it("names a doc by its heading and code by its lines", () => {
    const base = { n: 1, title: "", anchor: null, start: 4, end: 9, snippet: "" };
    expect(place({ ...base, source: "doc", path: "docs/a.md", heading: "Refunds" })).toBe("docs/a.md:4 · Refunds");
    expect(place({ ...base, source: "code", path: "app/a.py", heading: null })).toBe("app/a.py:4-9");
  });
});
