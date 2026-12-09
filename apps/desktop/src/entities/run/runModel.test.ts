import type { EvidenceStep, MapRun, StepPair } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { changedPairs, counts, liveRows, outcome, queueParts, sharePercent, shotIndexes, stepBeside, stripOrder } from "./runModel";

const step = (status: EvidenceStep["status"]): EvidenceStep => ({ journey: "j", id: "", name: status, status, detail: "", ms: null, screenshot: null, tree: null, route: null });
const run = (over: Partial<MapRun>): MapRun => ({ id: "r", screen: "home", command: "c", started_ms: 0, finished_ms: 1, exit_code: 0, interrupted: false, target: "", steps: [], output: "", current: null, pending: [], live: null, video: null, auto: false, ...over });

describe("map runs", () => {
  it("puts failed steps first and keeps the rest in order", () => {
    expect(stripOrder([step("pass"), step("fail"), step("skip"), step("fail")])).toEqual([1, 3, 0, 2]);
  });

  it("calls a run failed when a step failed, even with exit 0", () => {
    expect(outcome(run({}))).toBe("passed");
    expect(outcome(run({ steps: [step("pass"), step("fail")] }))).toBe("failed");
    expect(outcome(run({ exit_code: 1 }))).toBe("failed");
    expect(outcome(run({ finished_ms: null }))).toBe("running");
    expect(outcome(run({ interrupted: true, exit_code: null }))).toBe("stopped");
  });

  it("counts passed steps", () => {
    expect(counts(run({ steps: [step("pass"), step("fail"), step("skip")] }))).toEqual({ passed: 1, total: 3 });
  });

  it("lists a running run's steps: done, now, then still to come", () => {
    const rows = liveRows(run({ finished_ms: null, steps: [step("pass"), step("fail")], current: step("skip"), pending: [step("skip"), step("skip")] }));
    expect(rows.map((r) => r.state)).toEqual(["pass", "fail", "now", "next", "next"]);
    expect(rows.map((r) => r.index)).toEqual([0, 1, null, null, null]);
  });

  it("pages through the steps that have a screenshot, wrapping round", () => {
    const shot = (status: EvidenceStep["status"]) => ({ ...step(status), screenshot: "a.jpg" });
    const list = shotIndexes(run({ steps: [shot("pass"), step("pass"), shot("fail"), shot("pass")] }));
    expect(list).toEqual([0, 2, 3]);
    expect(stepBeside(list, 2, 1)).toBe(3);
    expect(stepBeside(list, 3, 1)).toBe(0);
    expect(stepBeside(list, 0, -1)).toBe(3);
    expect(stepBeside([], 5, 1)).toBe(5);
  });

  it("counts changed steps and rounds the changed share up from zero", () => {
    const pair = (change: StepPair["change"]): StepPair => ({ now: 0, before: 0, change, screen_change: null });
    expect(changedPairs([pair("same"), pair("status"), pair("gone"), pair("same")])).toBe(2);
    expect(sharePercent(0.012)).toBe(1);
    expect(sharePercent(0.004)).toBe(1);
    expect(sharePercent(0.256)).toBe(26);
  });

  it("sums up the run queue", () => {
    expect(queueParts({ current: null, waiting: [] })).toEqual({ current: null, waiting: 0, auto: false });
    const q = (name: string, auto: boolean) => ({ feature: "FEAT-1", screen: name.toLowerCase(), name, auto });
    expect(queueParts({ current: q("Cart", false), waiting: [q("Home", true)] })).toEqual({ current: "Cart", waiting: 1, auto: true });
  });
});
