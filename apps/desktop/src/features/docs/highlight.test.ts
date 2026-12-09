import { describe, expect, it } from "vitest";
import { highlightCode, type CodePart } from "./highlight";

const flat = (parts: CodePart[]): string => parts.map((p) => (p.parts ? flat(p.parts) : p.text)).join("");
const scopes = (parts: CodePart[]): string[] => parts.flatMap((p) => (p.parts ? [p.scope ?? "", ...scopes(p.parts)] : []));

describe("highlightCode", () => {
  it("colours known languages and keeps the text exactly", () => {
    const code = 'const total = 1 + 2; // sum\nconsole.log("<b>&amp;</b>")';
    const parts = highlightCode(code, "ts");
    expect(parts && flat(parts)).toBe(code);
    expect(parts && scopes(parts)).toEqual(expect.arrayContaining(["keyword", "number", "comment", "string"]));
    expect(highlightCode("npm i", "sh")).not.toBeNull();
  });

  it("leaves unknown or missing languages alone", () => {
    expect(highlightCode("x", "brainfuck")).toBeNull();
    expect(highlightCode("x", undefined)).toBeNull();
  });
});
