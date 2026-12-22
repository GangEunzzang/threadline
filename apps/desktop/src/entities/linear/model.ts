import type { LinearIssue, LinearState, LinearView } from "@threadline/api-client";

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "") + (parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? "") : "")).toUpperCase() || "?";
}

export const safeColor = (c: string | undefined): string | null => (c && /^#[0-9a-f]{3,8}$/i.test(c) ? c : null);

export function stateOf(view: LinearView, issue: LinearIssue): LinearState | undefined {
  return view.teams.find((t) => t.id === issue.team)?.states.find((s) => s.id === issue.state);
}

/** An issue by its key, whatever the case. */
export function issueByKey(view: LinearView | undefined, key: string | null | undefined): LinearIssue | undefined {
  if (!view || !key) return undefined;
  const k = key.toLowerCase();
  return view.issues.find((i) => i.key.toLowerCase() === k);
}
