import { describe, expect, it } from "vitest";
import type { MapScreenView } from "@threadline/api-client";
import { canUpdateJourney, causeLabel, changeCounts, shownRepair } from "./living";

const view = (over: Partial<MapScreenView>): MapScreenView => ({
  id: "cart",
  health: "failing",
  changed_by: [],
  last_run: null,
  latest: null,
  running: null,
  mark: null,
  out_of_date: [{ commit: "a1b2c3d", feature: null, title: "Rename Checkout", at_ms: 1 }],
  repair: null, photo: null,
  ...over,
});

describe("living map", () => {
  it("names causes by commit or feature", () => {
    expect(causeLabel({ commit: "a1b2c3d", feature: "FEAT-3", title: "FEAT-3: Coupons", at_ms: 0 })).toBe("a1b2c3d FEAT-3: Coupons");
    expect(causeLabel({ commit: null, feature: "FEAT-3", title: "Coupons", at_ms: 0 })).toBe("FEAT-3 Coupons");
  });

  it("counts changes by kind", () => {
    const c = (kind: "added" | "removed" | "out_of_date") => ({ kind, screen: "s", name: "S", route: "/", area: "A", causes: [] });
    expect(changeCounts([c("added"), c("out_of_date"), c("out_of_date")])).toEqual({ added: 1, removed: 0, stale: 2 });
  });

  it("offers Update journey only for a failing out-of-date screen nobody is fixing", () => {
    expect(canUpdateJourney(view({}))).toBe(true);
    expect(canUpdateJourney(view({ health: "passing" }))).toBe(false);
    expect(canUpdateJourney(view({ out_of_date: [] }))).toBe(false);
    const repair = { screen: "cart", feature: "FEAT-2", failed_run: "r", started_ms: 1, state: "building" as const, run: null, auto: false };
    expect(canUpdateJourney(view({ repair }))).toBe(false);
    expect(canUpdateJourney(view({ repair: { ...repair, state: "failed" } }))).toBe(true);
    expect(shownRepair(view({ repair }))?.state).toBe("building");
    expect(shownRepair(view({ repair: { ...repair, state: "passed" }, out_of_date: [] }))).toBeNull();
  });
});
