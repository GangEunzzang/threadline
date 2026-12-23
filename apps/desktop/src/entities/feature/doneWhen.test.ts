import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { doneWhenOf, reportedBy } from "./doneWhen";

const row = (id: string, status: "done" | "todo" | null) => ({ id, text: id, details: [], status, note: status ? "seen" : "" });
const feature = (purpose: "build" | "verify", reported = true) =>
  ({ done_when: { items: [row("a", "done"), row("b", "todo")], met: 1, total: 2, reported }, progress: { purpose, items: [], at_ms: 1 } }) as unknown as FeatureView;

describe("doneWhenOf", () => {
  it("is the daemon's count, the same whoever asks", () => {
    expect(doneWhenOf(feature("build"))).toMatchObject({ met: 1, total: 2, reported: true });
    expect(doneWhenOf(feature("verify")).items[0]?.note).toBe("seen");
  });

  it("says which run reported, so a screen can name it instead of hiding the count", () => {
    expect(reportedBy(feature("build"))).toBe("build");
    expect(reportedBy(feature("verify"))).toBe("verify");
    expect(reportedBy(feature("build", false))).toBeNull();
  });

  it("is empty for a feature with no items", () => {
    expect(doneWhenOf({} as FeatureView)).toEqual({ items: [], met: 0, total: 0, reported: false });
  });
});
