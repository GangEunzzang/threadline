import { describe, expect, it } from "vitest";
import { defaultTracker } from "./tracker";

describe("defaultTracker", () => {
  it("opens on the tracker the person connected, not on GitHub", () => {
    expect(defaultTracker([{ source: "github" }, { source: "linear" }])).toBe("linear");
    expect(defaultTracker([{ source: "github" }, { source: "jira" }])).toBe("jira");
  });
  it("falls back to GitHub, and to nothing", () => {
    expect(defaultTracker([{ source: "github" }])).toBe("github");
    expect(defaultTracker([])).toBeNull();
  });
});
