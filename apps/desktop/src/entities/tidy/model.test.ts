import { describe, expect, it } from "vitest";
import type { TidyProposal } from "@threadline/api-client";
import { grouped, reviewState } from "./model";

const p = (id: string, group: "map" | "docs"): TidyProposal => ({ id, group, change: group === "map" ? { op: "rename_screen", screen: id, name: "X" } : { op: "obsolete_doc", path: id }, reason: "", subject: id, before: "a", after: "b", also: [] });

describe("tidy review", () => {
  it("groups map first and leaves out empty groups", () => {
    expect(grouped([p("d", "docs"), p("m", "map")]).map((g) => [g.group, g.items.map((i) => i.id)])).toEqual([["map", ["m"]], ["docs", ["d"]]]);
    expect(grouped([p("d", "docs")]).map((g) => g.group)).toEqual(["docs"]);
  });

  it("says what to show for each run state", () => {
    const base = { proposals: [], running: false, note: null, ran_ms: null };
    expect(reviewState(undefined)).toBe("loading");
    expect(reviewState(base)).toBe("never");
    expect(reviewState({ ...base, running: true })).toBe("running");
    expect(reviewState({ ...base, ran_ms: 1, note: "no" })).toBe("failed");
    expect(reviewState({ ...base, ran_ms: 1 })).toBe("empty");
    expect(reviewState({ ...base, running: true, proposals: [p("m", "map")] })).toBe("list");
  });
});
