import type { DomainHit, LinkFound, SearchHit, SessionHit } from "@threadline/api-client";
import { plainText } from "../shared/plainText";
import { classifyPrompt, isSystemPrompt } from "../shared/systemPrompt";

export type Group = "Next" | "Links" | "Features" | "Screens" | "Domains" | "Docs" | "Designs" | "Sessions" | "Go to" | "Actions";
/** `quiet` commands show only once something is typed: one page of Settings, say. `hint` says what the command is, beside its label; `keys` is its shortcut, alone at the right. */
export type Command = { id: string; label: string; hint?: string; keys?: string; tag?: string; group: Group; run: () => void; rank?: number; quiet?: boolean };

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

const GROUP_ORDER: Group[] = ["Next", "Links", "Features", "Go to", "Actions", "Screens", "Domains", "Docs", "Designs", "Sessions"];

/** With nothing typed: one run per group, places before actions, each group in the order it was given. */
export function grouped(commands: Command[]): Command[] {
  return GROUP_ORDER.flatMap((g) => commands.filter((c) => c.group === g));
}

export function filterCommands(commands: Command[], query: string): Command[] {
  if (!query.trim()) return grouped(commands.filter((c) => !c.quiet));
  return commands
    .map((c) => ({ c, s: score(`${c.label} ${c.hint ?? ""}`, query) }))
    .filter((x): x is { c: Command; s: number } => x.s !== null)
    .sort((a, b) => a.s - b.s || a.c.label.length - b.c.label.length)
    .map((x) => x.c);
}

/** A local command's fit on the same 0–100 scale as `search.all`. */
const fit = (s: number) => (s === 0 ? 90 : s < 3 ? 75 - (s - 1) * 100 : 30);

const LIMITS: Record<Group, number> = { Next: 1, Links: 6, Features: 6, Screens: 6, Domains: 8, Docs: 6, Designs: 4, Sessions: 4, "Go to": 5, Actions: 5 };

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

/** Sessions rank under anything whose name fits, newest first: they match on what was said, not on a title. */
export const SESSION_RANK = 40;

/** A session search hit as a palette row: its title, and where and what matched as the hint. */
export function sessionRow(h: SessionHit, untitled: string, here: string): { id: string; label: string; hint: string } {
  const said = plainText((h.messages[0]?.parts ?? []).map((p) => p.text).join(""));
  const where = h.repo === here ? "" : `${h.repo_name} · `;
  // A session named after a message Threadline sent for the person has no title of its own.
  const title = h.title.trim();
  return { id: `session-${h.repo}-${h.agent}-${h.id}`, label: title && !isSystemPrompt(title) ? plainText(title) : untitled, hint: `${where}${classifyPrompt(said)?.label ?? said}` };
}

export type LinkRow = { id: string; label: string; hint: string; tag: "linked" | "collected" | "start"; to: { name: "feature"; id: string } | { name: "thread"; id: string } | { name: "new"; link: string } };

/** A pasted pull request or issue address as palette rows: the work already tied to it first, then starting a feature from it. */
export function linkRows(found: LinkFound, typed: string, start: (name: string) => string): LinkRow[] {
  const name = found.link.key ?? "";
  const rows: LinkRow[] = [
    ...found.features.map((f): LinkRow => ({ id: `link-feature-${f.id}`, label: `${f.id} · ${f.title}`, hint: name, tag: "linked", to: { name: "feature", id: f.id } })),
    ...found.threads.map((t): LinkRow => ({ id: `link-thread-${t.id}`, label: t.title, hint: name, tag: "collected", to: { name: "thread", id: t.id } })),
  ];
  if (found.can_start) rows.push({ id: "link-start", label: start(name), hint: (found.link.url ?? "").replace(/^https?:\/\//, ""), tag: "start", to: { name: "new", link: typed.trim() } });
  return rows;
}

export type DomainTarget = { name: "domain"; domain: string; method?: string; path?: string; file?: string };

/** A hit on the backend's domain map: the domain's page, with the endpoint open when the hit is one. */
export function domainHit(h: DomainHit, index: number): { label: string; hint: string; to: DomainTarget; rank: number } {
  const rank = Math.max(40, (h.kind === "domain" ? 88 : 82) - index * 2);
  if (h.kind === "endpoint" && h.method && h.path) return { label: `${h.method} ${h.path}`, hint: h.domain_name, to: { name: "domain", domain: h.domain, method: h.method, path: h.path, ...(h.file ? { file: h.file } : {}) }, rank };
  return { label: h.label, hint: h.kind === "table" ? h.domain_name : "", to: { name: "domain", domain: h.domain }, rank };
}
