import type { Decision, DecisionStatus, DecisionsView } from "@threadline/api-client";

export type StatusFilter = "all" | DecisionStatus;
export const FILTERS: StatusFilter[] = ["all", "accepted", "proposed", "superseded", "deprecated"];

/** Decisions that match the words, the status and the area picked. */
export function filter(list: Decision[], query: string, status: StatusFilter, area: string): Decision[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return list.filter((d) => {
    if (status !== "all" && d.status !== status) return false;
    if (area && !d.areas.some((a) => a.toLowerCase() === area.toLowerCase())) return false;
    const hay = `${d.title} ${d.decision} ${d.context} ${d.path}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** Months, newest first, each with its decisions; records without a date go last. */
export function byMonth(list: Decision[]): { month: string; items: Decision[] }[] {
  const out: { month: string; items: Decision[] }[] = [];
  for (const d of list) {
    const month = d.date?.slice(0, 7) ?? "";
    const last = out[out.length - 1];
    if (last && last.month === month) last.items.push(d);
    else out.push({ month, items: [d] });
  }
  return out;
}

export function tone(status: DecisionStatus): "ok" | "you" | "neutral" {
  if (status === "accepted") return "ok";
  if (status === "proposed") return "you";
  return "neutral";
}

/** Areas the filter offers: the repository's, then any a record names. */
export function areasOf(view: DecisionsView): string[] {
  const all = [...view.areas];
  for (const d of view.decisions) for (const a of d.areas) if (!all.some((x) => x.toLowerCase() === a.toLowerCase())) all.push(a);
  return all;
}

export function counts(list: Decision[]): Record<StatusFilter, number> {
  const out: Record<StatusFilter, number> = { all: list.length, accepted: 0, proposed: 0, superseded: 0, deprecated: 0, rejected: 0 };
  for (const d of list) out[d.status] += 1;
  return out;
}

/** A route for where a proposal came from. */
export function sourceRoute(link: string | null): { name: "feature"; id: string } | { name: "thread"; id: string } | { url: string } | null {
  if (!link) return null;
  if (link.startsWith("feature:")) return { name: "feature", id: link.slice(8) };
  if (link.startsWith("thread:")) return { name: "thread", id: link.slice(7) };
  if (/^https?:\/\//.test(link)) return { url: link };
  return null;
}

const plain = (s: string) => s.toLowerCase().replace(/[\s.,!?。…:;'"“”‘’-]+/g, "");

/** A draft whose decision only repeats its title says it once. */
export function saysTheSame(title: string, decision: string): boolean {
  const [a, b] = [plain(title), plain(decision)];
  return a === b || (a.length >= 8 && b.startsWith(a) && b.length - a.length <= 2);
}
