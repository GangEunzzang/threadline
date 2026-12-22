import type { TidyChange, TidyGroup, TidyProposal } from "@threadline/api-client";

export type TidyOp = TidyChange["op"];

export function grouped(proposals: TidyProposal[]): { group: TidyGroup; items: TidyProposal[] }[] {
  return (["map", "domains", "docs"] as const).map((group) => ({ group, items: proposals.filter((p) => p.group === group) })).filter((g) => g.items.length > 0);
}

/** What the review shows for a run: the list, a run going with nothing yet, nothing found, or a failure. */
export function reviewState(v: { proposals: TidyProposal[]; running: boolean; note: string | null; ran_ms: number | null } | undefined): "loading" | "list" | "running" | "failed" | "empty" | "never" {
  if (!v) return "loading";
  if (v.proposals.length > 0) return "list";
  if (v.running) return "running";
  if (v.note) return "failed";
  return v.ran_ms === null ? "never" : "empty";
}
