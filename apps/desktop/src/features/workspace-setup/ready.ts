export type RowState = "ok" | "fix" | "optional";

/**
 * The setup count: rows on screen with a check, out of those with a check or that need attention.
 * Optional rows and rows left out for this kind of repository count for neither.
 */
export function readyCount(states: (RowState | null)[]): { done: number; total: number } {
  const done = states.filter((s) => s === "ok").length;
  return { done, total: done + states.filter((s) => s === "fix").length };
}
