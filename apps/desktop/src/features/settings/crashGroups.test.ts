import type { CrashReport } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { freezeOf, groupCrashes } from "./crashGroups";

const report = (id: string, at_ms: number, summary: string, kind: CrashReport["kind"] = "hang", source: CrashReport["source"] = "app"): CrashReport => ({
  id,
  source,
  kind,
  at_ms,
  title: summary,
  summary,
  contains: ["message"],
  removed: { paths: 0, repos: 0, emails: 0, tokens: 0 },
  body: summary,
  issue_url: null,
});

describe("freezeOf", () => {
  it("reads how long a freeze lasted and whether the window was reloaded", () => {
    expect(freezeOf("The window stopped responding for 12 s")).toEqual({ secs: 12, reloaded: false });
    expect(freezeOf("The window stopped responding and was reloaded after 40 s")).toEqual({ secs: 40, reloaded: true });
    expect(freezeOf("The window stopped responding")).toEqual({ secs: null, reloaded: false });
    expect(freezeOf("TypeError: x is not a function")).toBeNull();
  });
});

describe("groupCrashes", () => {
  it("puts freezes of any length in one group, newest first, with the longest", () => {
    const groups = groupCrashes([report("a", 1, "The window stopped responding for 5 s"), report("b", 3, "The window stopped responding for 39 s"), report("c", 2, "The window stopped responding and was reloaded after 7 s")]);
    expect(groups).toHaveLength(1);
    expect(groups[0]?.reports.map((r) => r.id)).toEqual(["b", "c", "a"]);
    expect(groups[0]?.latest.id).toBe("b");
    expect(groups[0]?.longest).toBe(39);
  });

  it("keeps different errors and different sources apart, and orders groups by their newest report", () => {
    const groups = groupCrashes([
      report("e1", 10, "TypeError: reading 3 of undefined", "error"),
      report("e2", 30, "TypeError: reading 7 of undefined", "error"),
      report("p", 20, "boom", "panic", "daemon"),
      report("e3", 5, "RangeError: too deep", "error"),
    ]);
    expect(groups.map((g) => g.reports.map((r) => r.id))).toEqual([["e2", "e1"], ["p"], ["e3"]]);
    expect(groups[1]?.longest).toBeNull();
  });
});
