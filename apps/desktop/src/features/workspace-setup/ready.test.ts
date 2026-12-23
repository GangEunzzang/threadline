import { describe, expect, it } from "vitest";
import { readyCount } from "./ready";

describe("readyCount", () => {
  it("counts the checks on screen, not a fixed list of five", () => {
    expect(readyCount(["ok", "optional", "ok", "ok", "ok", "ok", "ok", "optional"])).toEqual({ done: 6, total: 6, optional: 2 });
  });

  it("adds rows that need attention to the total and leaves hidden rows out", () => {
    expect(readyCount(["ok", "fix", null, "optional", null, "ok"])).toEqual({ done: 2, total: 3, optional: 1 });
    expect(readyCount([])).toEqual({ done: 0, total: 0, optional: 0 });
  });
});
