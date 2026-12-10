import type { EvidenceStep, MapRun } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { journeyResult } from "./journeyResult";

const step = (journey: string, status: EvidenceStep["status"]): EvidenceStep => ({ journey, id: "", name: "s", status, detail: "", ms: null, screenshot: null, tree: null, route: null, hotspot: null });
const run = (steps: EvidenceStep[], finished: number | null = 2) => ({ id: "r", steps, finished_ms: finished }) as unknown as MapRun;

describe("journeyResult", () => {
  it("counts only the journey's own steps", () => {
    const r = run([step("Pay", "pass"), step("Pay", "fail"), step("Coupon", "pass")]);
    expect(journeyResult(r, "Pay")).toEqual({ state: "fail", passed: 1, total: 2 });
    expect(journeyResult(r, "Coupon")).toEqual({ state: "pass", passed: 1, total: 1 });
  });

  it("says nothing for a journey the run didn't report, or no run", () => {
    expect(journeyResult(run([step("Pay", "pass")]), "Coupon").state).toBe("none");
    expect(journeyResult(undefined, "Pay").state).toBe("none");
  });

  it("is running while the run goes", () => {
    expect(journeyResult(run([step("Pay", "pass")], null), "Pay")).toEqual({ state: "running", passed: 1, total: 1 });
  });
});
