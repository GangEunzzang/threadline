import { describe, expect, it } from "vitest";
import type { MapScreenView, MapView, QueuedRun, RunBatch } from "@threadline/api-client";
import { followTarget, nextScreen, withoutBatch } from "./follow";

const screen = (id: string, started?: number): MapScreenView => ({
  id,
  health: started ? "running" : "untested",
  changed_by: [],
  last_run: null,
  latest: null,
  running: started ? { run: `r-${id}`, feature: null, started_ms: started, step: null, done: 0, total: 0 } : null,
  mark: null,
  out_of_date: [],
  repair: null,
  photo: null,
});
const queued = (screen: string, batch = false): QueuedRun => ({ feature: null, screen, name: screen, auto: false, batch });
const batch = (finished: number | null = null): RunBatch => ({ id: "b1", scope: "all", started_ms: 1, finished_ms: finished, stopped: false, items: [] });
const view = (over: Partial<MapView>): MapView => ({ exists: true, map: { areas: [] }, screens: [], queue: { current: null, waiting: [], batch: null, ready: null, fixed: [] }, living: { follows: true, updates: [], repairs: [], auto_repair: false }, photos: null, can_photo: false, ...over });

describe("the run panel follows what runs", () => {
  it("follows Run all's screen, else the newest run, whoever started it", () => {
    expect(followTarget(view({}))).toBeNull();
    expect(followTarget(view({ screens: [screen("a", 5), screen("b", 9)] }))).toEqual({ screen: "b", key: "r-b" });
    expect(followTarget(view({ screens: [screen("a", 5)], queue: { current: queued("c", true), waiting: [], batch: batch(), ready: null, fixed: [] } }))).toEqual({ screen: "c", key: "b1" });
    expect(followTarget(view({ screens: [screen("a", 5)], queue: { current: null, waiting: [], batch: batch(10), ready: null, fixed: [] } }))).toEqual({ screen: "a", key: "r-a" });
    expect(followTarget(view({ queue: { current: null, waiting: [queued("d", true)], batch: batch(), ready: null, fixed: [] } }))).toEqual({ screen: "d", key: "b1" });
  });

  it("opens once per batch or run, unless closed during it, and moves only when following", () => {
    const t = { screen: "b", key: "b1" };
    expect(nextScreen(t, null, true, null, false)).toBe("b");
    expect(nextScreen(t, null, true, "b1", false)).toBeNull();
    expect(nextScreen(t, null, true, null, true)).toBeNull();
    expect(nextScreen(t, "a", true, null, true)).toBe("b");
    expect(nextScreen(t, "a", false, null, true)).toBeNull();
    expect(nextScreen(t, "b", true, null, true)).toBeNull();
    expect(nextScreen(null, "a", true, null, true)).toBeNull();
  });

  it("leaves Run all's entries out of the queue line", () => {
    const q = withoutBatch({ current: queued("a", true), waiting: [queued("b", true), { ...queued("c"), feature: "FEAT-1" }], batch: batch(), ready: null, fixed: [] });
    expect(q.current).toBeNull();
    expect(q.waiting.map((r) => r.screen)).toEqual(["c"]);
  });
});
