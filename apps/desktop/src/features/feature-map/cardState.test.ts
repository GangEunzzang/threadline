import type { MapScreenView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { cardState } from "./cardState";

const view = (over: Partial<MapScreenView> = {}): MapScreenView => ({
  id: "cart",
  health: "untested",
  changed_by: [],
  last_run: null,
  latest: null,
  running: null,
  mark: null,
  out_of_date: [],
  repair: null, photo: null,
  ...over,
});
const run = (steps: number, passed: number) => ({ id: "r", started_ms: 1, running: false, passed: steps === passed, steps, steps_passed: passed, cover: null, no_journey: false });

describe("cardState", () => {
  it("counts the newest run's steps", () => {
    expect(cardState(view({ health: "passing", latest: run(3, 3) }), false)).toEqual({ tone: "ok", word: "passing", count: "3/3" });
    expect(cardState(view({ health: "failing", latest: run(3, 2) }), false)).toEqual({ tone: "bad", word: "failing", count: "2/3" });
  });

  it("puts what needs a look before the count", () => {
    const cause = { commit: "abc", title: "Rename", feature: null, at_ms: 1 };
    expect(cardState(view({ health: "passing", latest: run(3, 3), out_of_date: [cause] }), false).word).toBe("outOfDate");
    expect(cardState(view({ mark: "new" }), false)).toMatchObject({ word: "new", tone: "accent" });
    expect(cardState(view({ mark: "removed", out_of_date: [cause] }), false)).toMatchObject({ word: "gone", tone: "bad" });
  });

  it("says no journey, waiting and not run without a count", () => {
    expect(cardState(view({ health: "no_journey", latest: run(0, 0) }), false)).toEqual({ tone: "none", word: "no_journey", count: null });
    expect(cardState(view(), true).word).toBe("waiting");
    expect(cardState(undefined, false)).toEqual({ tone: "none", word: "untested", count: null });
  });

  it("shows a run going now with its progress", () => {
    const running = { run: "r", feature: null, started_ms: 1, step: "Pay", done: 1, total: 4 };
    expect(cardState(view({ health: "passing", latest: run(3, 3), running }), false)).toEqual({ tone: "accent", word: "running", count: "1/4" });
  });
});
