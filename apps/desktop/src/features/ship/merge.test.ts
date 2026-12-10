import type { FeatureView, PrStatus } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { mergeBlock, offerAutoMerge, pickMethod } from "./merge";

const status = (extra: Partial<PrStatus> = {}): PrStatus => ({
  url: "u",
  state: "OPEN",
  checks: [],
  comments: [],
  draft: false,
  head: "h",
  base: "main",
  merge_state: "CLEAN",
  auto_merge: null,
  methods: [],
  auto_merge_allowed: true,
  host: "github",
  ...extra,
});
const feature = (stale = false) => ({ shipped: { stale } }) as unknown as FeatureView;

describe("merging from the app", () => {
  it("keeps the remembered method only while the repository allows it", () => {
    expect(pickMethod("rebase", status())).toBe("rebase");
    expect(pickMethod("rebase", status({ methods: ["squash", "merge"] }))).toBe("squash");
    expect(pickMethod(null, status({ methods: ["merge"] }))).toBe("merge");
  });

  it("says why a merge can't go ahead", () => {
    expect(mergeBlock(status(), feature())).toBeNull();
    expect(mergeBlock(status(), feature(true))).toBe("stale");
    expect(mergeBlock(status({ draft: true }), feature())).toBe("draft");
    expect(mergeBlock(status({ merge_state: "DIRTY" }), feature())).toBe("conflicts");
  });

  it("offers auto-merge only while something still holds the merge back", () => {
    expect(offerAutoMerge(status())).toBe(false);
    expect(offerAutoMerge(status({ checks: [{ name: "ci", state: "pending", url: null }] }))).toBe(true);
    expect(offerAutoMerge(status({ merge_state: "BLOCKED", auto_merge_allowed: false }))).toBe(false);
    expect(offerAutoMerge(status({ merge_state: "BLOCKED", auto_merge: "squash" }))).toBe(false);
  });
});
