export type RowState = "ok" | "fix" | "optional";

/**
 * The setup count: rows on screen with a check, out of those with a check or that need attention.
 * Optional rows are counted apart; rows left out for this kind of repository count for nothing.
 */
export function readyCount(states: (RowState | null)[]): { done: number; total: number; optional: number } {
  const done = states.filter((s) => s === "ok").length;
  return { done, total: done + states.filter((s) => s === "fix").length, optional: states.filter((s) => s === "optional").length };
}
