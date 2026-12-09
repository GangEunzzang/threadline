import type { EvidenceStep, MapRun, QueueView, StepPair } from "@threadline/api-client";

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

export type LiveRow = { step: EvidenceStep; state: "pass" | "fail" | "skip" | "now" | "next"; index: number | null };

/** Every step of a run in the order it goes: done ones with their result, the one on screen now, then the ones still to come. */
export function liveRows(run: MapRun): LiveRow[] {
  return [
    ...run.steps.map((step, index) => ({ step, state: step.status, index })),
    ...(run.current ? [{ step: run.current, state: "now" as const, index: null }] : []),
    ...run.pending.map((step) => ({ step, state: "next" as const, index: null })),
  ];
}

/** Steps that have a screenshot, as indexes into run.steps: what the full-size viewer pages through. */
export function shotIndexes(run: MapRun): number[] {
  return run.steps.flatMap((s, i) => (s.screenshot ? [i] : []));
}

/** The step one place before or after `at` among `list`, wrapping round. */
export function stepBeside(list: number[], at: number, by: 1 | -1): number {
  if (list.length === 0) return at;
  const here = list.indexOf(at);
  if (here < 0) return list[0] ?? at;
  return list[(here + by + list.length) % list.length] ?? at;
}

/** How many steps carry the "changed" tag. */
export function changedPairs(pairs: StepPair[]): number {
  return pairs.filter((p) => p.change !== "same").length;
}

/** A share of changed pixels as a whole percent, never 0 for a change that counted. */
export function sharePercent(share: number): number {
  return Math.max(1, Math.round(share * 100));
}

/** The run queue in one line's worth of parts: what runs now and how many wait. */
export function queueParts(queue: QueueView): { current: string | null; waiting: number; auto: boolean } {
  return { current: queue.current?.name ?? null, waiting: queue.waiting.length, auto: Boolean(queue.current?.auto) || queue.waiting.some((q) => q.auto) };
}
