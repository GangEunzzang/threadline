import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { doneWhenOf } from "./doneWhen";

const row = (id: string, status: "done" | "todo" | null) => ({ id, text: id, details: [], status, note: status ? "seen" : "" });
const feature = (purpose: "build" | "verify") =>
  ({ done_when: { items: [row("a", "done"), row("b", "todo")], met: 1, total: 2, reported: true }, progress: { purpose, items: [], at_ms: 1 } }) as unknown as FeatureView;

describe("doneWhenOf", () => {
  it("is the daemon's count, untouched", () => {
    expect(doneWhenOf(feature("build"))).toMatchObject({ met: 1, total: 2, reported: true });
    expect(doneWhenOf(feature("build"), "build").items[0]?.note).toBe("seen");
  });

  it("keeps the items but not another run's report", () => {
    const view = doneWhenOf(feature("build"), "verify");
    expect(view).toMatchObject({ met: 0, total: 2, reported: false });
    expect(view.items.map((i) => i.status)).toEqual([null, null]);
  });

  it("is empty for a feature with no items", () => {
    expect(doneWhenOf({} as FeatureView)).toEqual({ items: [], met: 0, total: 0, reported: false });
  });
});
