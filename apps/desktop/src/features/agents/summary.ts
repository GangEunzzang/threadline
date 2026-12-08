import type { RunRecord } from "@threadline/api-client";

export type Spend = { agent: string; runs: number; today: number; week: number; total: number };

const DAY = 24 * 60 * 60 * 1000;

/** Spend per agent from finished runs; today starts at local midnight. */
export function spend(runs: RunRecord[], now: number): Spend[] {
  const midnight = new Date(now);
  midnight.setHours(0, 0, 0, 0);
  const by = new Map<string, Spend>();
  for (const r of runs) {
    const s = by.get(r.agent) ?? { agent: r.agent, runs: 0, today: 0, week: 0, total: 0 };
    const cost = r.cost_usd ?? 0;
    s.runs += 1;
    s.total += cost;
    if (r.started_ms >= midnight.getTime()) s.today += cost;
    if (r.started_ms >= now - 7 * DAY) s.week += cost;
    by.set(r.agent, s);
  }
  return [...by.values()].sort((a, b) => b.total - a.total);
}
