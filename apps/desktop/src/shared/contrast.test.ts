import { describe, expect, it } from "vitest";
import { contrast, darkenUntil } from "./contrast";

describe("contrast", () => {
  it("matches the WCAG formula", () => {
    expect(contrast("#000000", "#FFFFFF")).toBeCloseTo(21, 0);
    expect(contrast("#FFFFFF", "#FFFFFF")).toBeCloseTo(1, 5);
    expect(contrast("nope", "#fff")).toBeNull();
  });

  it("darkens a color until white text passes AA", () => {
    const fixed = darkenUntil("#E8590C", "#FFFFFF");
    expect(fixed).not.toBeNull();
    expect(contrast(fixed!, "#FFFFFF")!).toBeGreaterThanOrEqual(4.5);
  });
});
