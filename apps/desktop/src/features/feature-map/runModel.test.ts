import type { EvidenceStep, MapRun } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { counts, outcome, stripOrder } from "./runModel";

const step = (status: EvidenceStep["status"]): EvidenceStep => ({ journey: "j", id: "", name: status, status, detail: "", ms: null, screenshot: null, tree: null, route: null });
const run = (over: Partial<MapRun>): MapRun => ({ id: "r", screen: "home", command: "c", started_ms: 0, finished_ms: 1, exit_code: 0, interrupted: false, target: "", steps: [], output: "", ...over });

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
});
