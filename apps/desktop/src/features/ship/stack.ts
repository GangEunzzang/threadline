import type { StackEntry } from "@threadline/api-client";

export type StackNote = { kind: "parent"; parent: string; base: string } | { kind: "child"; child: string; base: string };

/** What happens to the open feature, or the one on top of it, when the one below lands. The list is top first. */
export function stackNote(list: StackEntry[]): StackNote | null {
  const i = list.findIndex((e) => e.current);
  if (i < 0 || list.length < 2) return null;
  const base = list.at(-1)?.on ?? "";
  const below = list[i + 1];
  if (below && below.state !== "merged") return { kind: "parent", parent: below.id, base };
  const above = list[i - 1];
  if (above) return { kind: "child", child: above.id, base };
  return null;
}

export type Badge = StackEntry["state"] | "draft" | "auto";

/** The row's badge: a draft or auto-merge says more than plain "open". */
export function badgeOf(e: StackEntry): Badge {
  if (e.state !== "open") return e.state;
  if (e.draft) return "draft";
  return e.auto_merge ? "auto" : "open";
}
