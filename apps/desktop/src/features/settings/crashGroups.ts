import type { CrashReport } from "@threadline/api-client";

export type CrashGroup = {
  key: string;
  /** Newest first. */
  reports: CrashReport[];
  latest: CrashReport;
  /** The longest freeze in the group, in seconds, when its reports are freezes. */
  longest: number | null;
};

const FREEZE = /^The window stopped responding(?: and was reloaded after| for)? ?(\d+)? ?s?$/;

export type Freeze = { secs: number | null; reloaded: boolean };

/** What a freeze report's summary says, so it can be shown in the interface language. */
export function freezeOf(summary: string): Freeze | null {
  const m = FREEZE.exec(summary.trim());
  if (!m) return null;
  return { secs: m[1] ? Number(m[1]) : null, reloaded: summary.includes("reloaded") };
}

/** Reports that differ only in their numbers are the same report many times. */
function keyOf(r: CrashReport): string {
  const freeze = r.kind === "hang" && freezeOf(r.summary);
  return `${r.source}:${r.kind}:${freeze ? "freeze" : r.summary.replace(/\d+/g, "#")}`;
}

/** Identical reports as one group with a count, groups ordered by their newest report. */
export function groupCrashes(reports: CrashReport[]): CrashGroup[] {
  const groups = new Map<string, CrashReport[]>();
  for (const r of [...reports].sort((a, b) => b.at_ms - a.at_ms)) {
    const key = keyOf(r);
    const list = groups.get(key);
    if (list) list.push(r);
    else groups.set(key, [r]);
  }
  return [...groups.entries()].map(([key, list]) => {
    const secs = list.map((r) => freezeOf(r.summary)?.secs ?? null).filter((n): n is number => n !== null);
    return { key, reports: list, latest: list[0]!, longest: secs.length > 0 ? Math.max(...secs) : null };
  });
}
