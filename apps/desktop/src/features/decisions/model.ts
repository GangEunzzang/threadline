import type { Decision, DecisionDraft, DecisionStatus, DecisionsView, SourceKind } from "@threadline/api-client";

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

export type QuotedPart = "fieldTitle" | "decision" | "question" | "context" | "consequences";

/**
 * A caught decision as rows of what was said, the decision first. The title is left out when the decision already says it,
 * and a spec answer's context is the question it answered.
 */
export function quotedRows(d: Pick<DecisionDraft, "title" | "decision" | "context" | "consequences">, kind: SourceKind): { part: QuotedPart; text: string; lead: boolean }[] {
  const rows: { part: QuotedPart; text: string; lead: boolean }[] = [];
  const covered = d.decision.trim() !== "" && plain(d.decision).includes(plain(d.title));
  if (!covered && d.title.trim()) rows.push({ part: d.decision.trim() ? "fieldTitle" : "decision", text: d.title, lead: true });
  if (d.decision.trim()) rows.push({ part: "decision", text: d.decision, lead: covered });
  if (d.context.trim()) rows.push({ part: kind === "spec" ? "question" : "context", text: d.context, lead: false });
  if (d.consequences.trim()) rows.push({ part: "consequences", text: d.consequences, lead: false });
  return rows;
}
