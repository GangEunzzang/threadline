import type { FeatureView, MergeStyle, PrStatus } from "@threadline/api-client";

const ALL: MergeStyle[] = ["squash", "merge", "rebase"];

/** Methods the repository allows; all of them when GitHub didn't say. */
export function allowedMethods(status: PrStatus): MergeStyle[] {
  return status.methods.length > 0 ? status.methods : ALL;
}

/** The remembered method when the repository still allows it, else the first allowed one. */
export function pickMethod(saved: MergeStyle | null, status: PrStatus): MergeStyle {
  const allowed = allowedMethods(status);
  return saved && allowed.includes(saved) ? saved : (allowed[0] ?? "squash");
}

export type MergeBlock = "stale" | "conflicts" | "draft" | null;

/** Why the pull request can't be merged from here right now. */
export function mergeBlock(status: PrStatus, feature: FeatureView): MergeBlock {
  if (feature.shipped?.stale) return "stale";
  if (status.draft) return "draft";
  if (status.merge_state.toUpperCase() === "DIRTY") return "conflicts";
  return null;
}

/** Other repositories of the feature whose pull request still waits to be merged. */
export function openLinked(feature: FeatureView) {
  return feature.linked.filter((l) => l.shipped?.url && !l.shipped.merged && !l.shipped.closed);
}

/** Auto-merge helps while checks or reviews still hold the merge back. */
export function offerAutoMerge(status: PrStatus): boolean {
  const waiting = status.checks.some((c) => c.state === "pending") || ["BLOCKED", "UNSTABLE", "UNKNOWN"].includes(status.merge_state.toUpperCase());
  return status.auto_merge_allowed && !status.auto_merge && !status.draft && waiting;
}
