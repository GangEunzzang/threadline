import { describe, expect, it } from "vitest";
import { fixPrompt } from "./fixPrompt";

describe("fixPrompt", () => {
  it("includes the command and keeps only the end of long output", () => {
    const text = fixPrompt("npm test", `${"x".repeat(5000)}END`);
    expect(text).toContain("`npm test`");
    expect(text).toContain("END");
    expect(text.length).toBeLessThan(4300);
  });
});
