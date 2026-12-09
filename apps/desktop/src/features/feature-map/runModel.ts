import type { EvidenceStep, MapRun } from "@threadline/api-client";

/** Steps in the order to look at them: failures first, then the rest as they ran. */
export function stripOrder(steps: EvidenceStep[]): number[] {
  const late = (i: number) => Number(steps[i]?.status !== "fail");
  return steps.map((_, i) => i).sort((a, b) => late(a) - late(b) || a - b);
}

export type RunOutcome = "running" | "passed" | "failed" | "stopped";

export function outcome(run: MapRun): RunOutcome {
  if (run.finished_ms === null) return "running";
  if (run.interrupted) return "stopped";
  return run.exit_code === 0 && !run.steps.some((s) => s.status === "fail") ? "passed" : "failed";
}

export function counts(run: MapRun): { passed: number; total: number } {
  return { passed: run.steps.filter((s) => s.status === "pass").length, total: run.steps.length };
}
