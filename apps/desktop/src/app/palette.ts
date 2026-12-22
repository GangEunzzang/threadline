import type { DomainHit, SearchHit } from "@threadline/api-client";

export type Group = "Features" | "Screens" | "Domains" | "Docs" | "Designs" | "Go to" | "Actions";
export type Command = { id: string; label: string; hint?: string; tag?: string; group: Group; run: () => void; rank?: number };

/** Prefix beats substring beats in-order letters; lower is better, null is no match. */
export function score(label: string, query: string): number | null {
  const l = label.toLowerCase();
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  if (l.startsWith(q)) return 0;
  const at = l.indexOf(q);
  if (at >= 0) return 1 + at / 100;
  let i = 0;
  for (const ch of l) if (ch === q[i]) i++;
  return i === q.length ? 3 : null;
}

export function filterCommands(commands: Command[], query: string): Command[] {
  if (!query.trim()) return commands;
  return commands
    .map((c) => ({ c, s: score(`${c.label} ${c.hint ?? ""}`, query) }))
    .filter((x): x is { c: Command; s: number } => x.s !== null)
    .sort((a, b) => a.s - b.s || a.c.label.length - b.c.label.length)
    .map((x) => x.c);
}

/** A local command's fit on the same 0–100 scale as `search.all`. */
const fit = (s: number) => (s === 0 ? 90 : s < 3 ? 75 - (s - 1) * 100 : 30);

const LIMITS: Record<Group, number> = { Features: 6, Screens: 6, Domains: 8, Docs: 6, Designs: 4, "Go to": 5, Actions: 5 };

/** Local commands and repository hits in one list: groups ordered by their best fit, a few items each. */
export function mergeResults(commands: Command[], hits: Command[], query: string): Command[] {
  if (!query.trim()) return commands;
  const local = filterCommands(commands, query).map((c) => ({ ...c, rank: fit(score(`${c.label} ${c.hint ?? ""}`, query) ?? 3) }));
  const byGroup = new Map<Group, Command[]>();
  for (const c of [...local, ...hits]) byGroup.set(c.group, [...(byGroup.get(c.group) ?? []), c]);
  const groups = [...byGroup.entries()].map(([g, list]) => {
    const sorted = [...list].sort((a, b) => (b.rank ?? 0) - (a.rank ?? 0)).slice(0, LIMITS[g]);
    return { g, list: sorted, best: sorted[0]?.rank ?? 0 };
  });
  groups.sort((a, b) => b.best - a.best);
  return groups.flatMap((x) => x.list);
}

export type HitTarget = { name: "screen"; screen: string } | { name: "docs"; path: string; anchor?: string } | { name: "design"; screen: string } | { name: "feature"; id: string };

/** Where a repository search hit opens, and the group it shows under; features come from the local list. */
export function hitTarget(h: SearchHit): { group: Group; to: HitTarget } | null {
  switch (h.kind) {
    case "screen":
      return { group: "Screens", to: { name: "screen", screen: h.key } };
    case "doc":
      return { group: "Docs", to: { name: "docs", path: h.key } };
    case "heading":
      return { group: "Docs", to: { name: "docs", path: h.key, anchor: h.anchor ?? undefined } };
    case "design":
      return { group: "Designs", to: { name: "design", screen: h.key } };
    default:
      return null;
  }
}

export type DomainTarget = { name: "domain"; domain: string; method?: string; path?: string };

/** A hit on the backend's domain map: the domain's page, with the endpoint open when the hit is one. */
export function domainHit(h: DomainHit, index: number): { label: string; hint: string; to: DomainTarget; rank: number } {
  const rank = Math.max(40, (h.kind === "domain" ? 88 : 82) - index * 2);
  if (h.kind === "endpoint" && h.method && h.path) return { label: `${h.method} ${h.path}`, hint: h.domain_name, to: { name: "domain", domain: h.domain, method: h.method, path: h.path }, rank };
  return { label: h.label, hint: h.kind === "table" ? h.domain_name : "", to: { name: "domain", domain: h.domain }, rank };
}
