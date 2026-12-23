import type { DomainAreaView, DomainCard, DomainChange, DomainPage, DomainUpdate, DomainsView, Table } from "@threadline/api-client";
import { create } from "zustand";

export type Filter = "all" | "changed" | "noDocs";

/** Areas with only the domains a filter and a search keep; empty areas drop out. */
export function filterAreas(areas: DomainAreaView[], filter: Filter, area: string | null, query = ""): DomainAreaView[] {
  const q = query.trim().toLowerCase();
  const named = (d: DomainCard) => !q || d.name.toLowerCase().includes(q) || d.id.toLowerCase().includes(q) || d.dirs.some((dir) => dir.toLowerCase().includes(q));
  const keep = (d: DomainCard) => named(d) && (filter === "changed" ? d.commits > 0 : filter === "noDocs" ? d.docs === 0 : true);
  return areas
    .filter((a) => area === null || a.name === area)
    .map((a) => ({ ...a, domains: a.domains.filter(keep) }))
    .filter((a) => a.domains.length > 0);
}

/** The Map's numbers, counted once from the areas it draws: every header, tab and sentence that names one reads it here. */
export function counts(areas: DomainAreaView[]): { all: number; areas: number; changed: number; noDocs: number } {
  const all = areas.flatMap((a) => a.domains);
  return { all: all.length, areas: areas.filter((a) => a.domains.length > 0).length, changed: all.filter((d) => d.commits > 0).length, noDocs: all.filter((d) => d.docs === 0).length };
}

/** How many columns of the grid an area takes: as many as it has cards while that leaves room for a neighbour, else the whole row. */
export function areaSpan(cards: number, columns: number): number | "row" {
  return cards > 0 && cards < columns ? cards : "row";
}

/**
 * Areas in the order they are drawn: a short area is followed by the next short ones that fit beside it, so a row is not left
 * mostly empty. Only areas of the same `kind` (Threadline's names, names from the code, the catch-all) are brought together,
 * so the kinds stay in their order; everything else keeps its place.
 */
export function packAreas<A extends { name: string; domains: unknown[] }>(areas: readonly A[], columns: number, folded: (area: A) => boolean = () => false, kind: (area: A) => number = () => 0): A[] {
  const span = (a: A) => (folded(a) ? "row" : areaSpan(a.domains.length, columns));
  const left = [...areas];
  const out: A[] = [];
  while (left.length) {
    const first = left.shift() as A;
    out.push(first);
    let room = span(first);
    if (room === "row") continue;
    room = columns - room;
    for (let i = 0; i < left.length && room > 0; ) {
      const next = left[i] as A;
      const takes = span(next);
      if (takes !== "row" && takes <= room && kind(next) === kind(first)) {
        room -= takes;
        out.push(...left.splice(i, 1));
      } else i++;
    }
  }
  return out;
}

/** A domain page's rule and work numbers and the rows under them, from one place. */
export function pageCounts(p: Pick<DomainPage, "rules" | "rules_everywhere" | "work" | "work_total">): { rules: number; everywhere: number; work: number; workHidden: number } {
  return { rules: p.rules.length, everywhere: p.rules_everywhere, work: p.work_total, workHidden: Math.max(0, p.work_total - p.work.length) };
}

/** How much of a domain its docs mention, 0 to 1; 0 when there is nothing to mention. */
export function coverage(d: Pick<DomainCard, "covered" | "coverable">): number {
  return d.coverable > 0 ? Math.min(1, d.covered / d.coverable) : 0;
}

/** The share of a domain its docs mention, as a whole percent; null when under one percent but not nothing. */
export function coveragePercent(d: Pick<DomainCard, "covered" | "coverable">): number | null {
  const share = coverage(d);
  return share > 0 && share < 0.01 ? null : Math.round(share * 100);
}

/** Which map a repository shows: its screens, its domains, or both behind a switch. */
export function mapMode(view: Pick<DomainsView, "kind" | "exists" | "scanning"> | undefined, screensExist: boolean): "screens" | "domains" | "both" | "wait" {
  if (!view) return screensExist ? "screens" : "wait";
  if (!view.exists) return view.scanning && !screensExist ? "wait" : "screens";
  return screensExist || view.kind === "both" ? "both" : "domains";
}

export function changeCounts(changes: DomainChange[]): { added: number; removed: number; changed: number } {
  const n = (kind: DomainChange["kind"]) => changes.filter((c) => c.kind === kind).length;
  return { added: n("added"), removed: n("removed"), changed: n("changed") };
}

/** The domains an update touched, most changes first. */
export function touched(update: DomainUpdate): { id: string; name: string; n: number }[] {
  const by = new Map<string, { id: string; name: string; n: number }>();
  for (const c of update.changes) {
    const row = by.get(c.domain) ?? { id: c.domain, name: c.domain_name, n: 0 };
    row.n += 1;
    by.set(c.domain, row);
  }
  return [...by.values()].sort((a, b) => b.n - a.n || a.name.localeCompare(b.name));
}

export type DiagramNode = { name: string; own: boolean; x: number; y: number; w: number };
export type DiagramEdge = { from: string; to: string; kind: Table["relations"][number]["kind"]; x1: number; y1: number; x2: number; y2: number };
export const NODE_H = 26;
const GAP_Y = 12;
const COL_GAP = 96;
const CHAR = 6.6;
const MOST = 14;
export const BOW = 28;

/** A small two-column picture: the domain's tables that point somewhere on the left, the tables outside it they point at on the right. Tables with no relation are left out. */
export function diagram(tables: Table[]): { nodes: DiagramNode[]; edges: DiagramEdge[]; width: number; height: number; more: number; unrelated: number } {
  const all = new Set(tables.map((t) => t.name));
  const pointedAt = new Set(tables.flatMap((t) => t.relations.filter((r) => r.to !== t.name && all.has(r.to)).map((r) => r.to)));
  const related = tables.filter((t) => t.relations.some((r) => r.to !== t.name) || pointedAt.has(t.name));
  const shown = related.slice(0, MOST);
  const own = new Set(shown.map((t) => t.name));
  const outside: string[] = [];
  for (const t of shown) for (const r of t.relations) if (!all.has(r.to) && !outside.includes(r.to) && outside.length < MOST) outside.push(r.to);
  const width = (names: string[]) => Math.max(72, ...names.map((n) => Math.round(n.length * CHAR) + 20));
  const leftW = width(shown.map((t) => t.name));
  const rightW = outside.length ? width(outside) : 0;
  const place = (names: string[], x: number, w: number, isOwn: boolean): DiagramNode[] => names.map((name, i) => ({ name, own: isOwn, x, y: i * (NODE_H + GAP_Y), w }));
  // Links between two of the domain's own tables bow out to the left, so the left column sits in from the edge.
  const inset = shown.some((t) => t.relations.some((r) => r.to !== t.name && own.has(r.to))) ? BOW : 0;
  const nodes = [...place(shown.map((t) => t.name), inset, leftW, true), ...place(outside, inset + leftW + COL_GAP, rightW, false)];
  const at = (name: string) => nodes.find((n) => n.name === name);
  const edges: DiagramEdge[] = [];
  for (const t of shown) {
    const a = at(t.name);
    for (const r of t.relations) {
      const b = at(r.to);
      if (!a || !b || a === b || edges.some((e) => (e.from === t.name && e.to === r.to) || (e.from === r.to && e.to === t.name))) continue;
      const sameColumn = a.x === b.x;
      edges.push({ from: t.name, to: r.to, kind: r.kind, x1: sameColumn ? a.x : a.x + a.w, y1: a.y + NODE_H / 2, x2: b.x, y2: b.y + NODE_H / 2 });
    }
  }
  const rows = Math.max(shown.length, outside.length, 1);
  return { nodes, edges, width: inset + leftW + (outside.length ? COL_GAP + rightW : 0), height: rows * (NODE_H + GAP_Y) - GAP_Y, more: related.length - shown.length, unrelated: tables.length - related.length };
}

const TAB_KEY = "threadline.map.tab";

function savedTabs(): Record<string, "screens" | "domains"> {
  try {
    return JSON.parse(localStorage.getItem(TAB_KEY) ?? "{}") as Record<string, "screens" | "domains">;
  } catch {
    return {};
  }
}

/** Which map was last looked at in each repository that has both. */
export const useMapTab = create<{ tabs: Record<string, "screens" | "domains">; set: (repo: string, tab: "screens" | "domains") => void }>((set) => ({
  tabs: savedTabs(),
  set: (repo, tab) =>
    set((s) => {
      const tabs = { ...s.tabs, [repo]: tab };
      localStorage.setItem(TAB_KEY, JSON.stringify(tabs));
      return { tabs };
    }),
}));

const CLOSED_KEY = "threadline.map.closedAreas";

function savedClosed(): Record<string, string[]> {
  try {
    return JSON.parse(localStorage.getItem(CLOSED_KEY) ?? "{}") as Record<string, string[]>;
  } catch {
    return {};
  }
}

/** Which areas of each repository's domain map are folded. */
export const useClosedAreas = create<{ closed: Record<string, string[]>; set: (repo: string, areas: string[]) => void }>((set) => ({
  closed: savedClosed(),
  set: (repo, areas) =>
    set((s) => {
      const closed = { ...s.closed, [repo]: areas };
      localStorage.setItem(CLOSED_KEY, JSON.stringify(closed));
      return { closed };
    }),
}));
