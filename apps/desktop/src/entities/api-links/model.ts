import type { ImpactView, LinkedRepoView, ScreenUse } from "@threadline/api-client";

/** A screen's requests in the order they are shown: calls nothing answers, then by backend, then the rest. */
export function groupUses(uses: ScreenUse[]): { missing: ScreenUse[]; known: { repo: string; uses: ScreenUse[] }[]; elsewhere: ScreenUse[] } {
  const known: { repo: string; uses: ScreenUse[] }[] = [];
  for (const u of uses.filter((u) => u.state === "known")) {
    const repo = u.repo ?? "";
    const group = known.find((g) => g.repo === repo);
    if (group) group.uses.push(u);
    else known.push({ repo, uses: [u] });
  }
  return { missing: uses.filter((u) => u.state === "missing"), known, elsewhere: uses.filter((u) => u.state === "elsewhere") };
}

export type Headline = { kind: "clear" } | { kind: "unlinked"; endpoints: number } | { kind: "reached"; endpoints: number; screens: number; callers: number; broken: number };

/** What an impact comes down to. Nothing to say when no endpoint moved and no call misses. */
export function impactHeadline(v: ImpactView): Headline | null {
  if (!v.applies || (v.changes.length === 0 && v.broken.length === 0)) return null;
  if (v.checked.length === 0) return { kind: "unlinked", endpoints: v.changes.length };
  const callers = v.changes.reduce((n, c) => n + c.callers.length, 0);
  if (callers === 0 && v.broken.length === 0) return { kind: "clear" };
  return { kind: "reached", endpoints: v.changes.filter((c) => c.callers.length > 0).length, screens: v.screens, callers, broken: v.broken.length };
}

/** Which side of a connection a repository is on, by what was found in it. */
export function linkLine(r: LinkedRepoView): "unavailable" | "reading" | "both" | "backend" | "client" | "none" {
  if (!r.available) return "unavailable";
  if (r.scanning) return "reading";
  if (r.endpoints > 0 && r.calls > 0) return "both";
  if (r.endpoints > 0) return "backend";
  if (r.calls > 0) return "client";
  return "none";
}
