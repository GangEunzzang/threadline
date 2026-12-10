import type { MapRun } from "@threadline/api-client";

export type JourneyResult = { state: "pass" | "fail" | "running" | "none"; passed: number; total: number };

/** How a journey did in a run, from the steps the run reported under its name. */
export function journeyResult(run: MapRun | undefined, journey: string): JourneyResult {
  if (!run) return { state: "none", passed: 0, total: 0 };
  const steps = run.steps.filter((s) => s.journey === journey);
  const passed = steps.filter((s) => s.status === "pass").length;
  if (run.finished_ms === null) return { state: "running", passed, total: steps.length };
  if (steps.length === 0) return { state: "none", passed: 0, total: 0 };
  return { state: steps.some((s) => s.status === "fail") ? "fail" : "pass", passed, total: steps.length };
}
