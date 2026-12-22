import type { SessionRow, SessionSearchQuery } from "@threadline/api-client";

export type Where = "all" | "threadline" | "outside";
export type AgentFilter = "any" | "claude_code" | "codex";
export type Place = "threadline" | "terminal" | "vscode" | "script" | "orca" | "other";

/** Where a session was started, from what its agent recorded. */
export function placeOf(row: SessionRow): Place {
  if (row.started_here) return "threadline";
  const o = row.summary.origin.toLowerCase();
  if (o === "cli" || o === "codex_cli_rs" || o === "codex-tui" || o === "codex_tui") return "terminal";
  if (o.includes("vscode") || o.includes("cursor")) return "vscode";
  if (o.startsWith("sdk") || o === "codex_exec") return "script";
  if (o === "orca") return "orca";
  return "other";
}

/** The session's folder relative to the repository; empty when it is the repository itself. */
export function folderOf(row: SessionRow, repo: string): string {
  const cwd = row.summary.cwd.replace(/\/+$/, "");
  const root = repo.replace(/\/+$/, "");
  for (const r of [root, `/private${root}`]) {
    if (cwd === r) return "";
    if (cwd.startsWith(`${r}/`)) return cwd.slice(r.length + 1);
  }
  return cwd;
}

export function filterRows(rows: SessionRow[], where: Where, agent: AgentFilter): SessionRow[] {
  return rows.filter((r) => (where === "all" || (where === "threadline") === r.started_here) && (agent === "any" || r.summary.agent === agent));
}

export type Scope = "repo" | "all";
export type RoleFilter = "any" | "user" | "agent" | "tool";
export type Range = "any" | "day" | "week" | "month" | "year";

const DAY = 86_400_000;
const RANGE_MS: Record<Exclude<Range, "any">, number> = { day: DAY, week: 7 * DAY, month: 30 * DAY, year: 365 * DAY };

export type SearchFilters = { scope: Scope; role: RoleFilter; agent: AgentFilter; range: Range };
export const NO_FILTERS: SearchFilters = { scope: "repo", role: "any", agent: "any", range: "any" };

/** The request for one page of a search, from the screen's filters. `now` is rounded to the minute so the request stays the same while typing. */
export function searchParams(query: string, filters: SearchFilters, repo: string, repos: string[], now: number, cursor?: string): SessionSearchQuery {
  const minute = Math.floor(now / 60_000) * 60_000;
  return {
    query: query.trim(),
    repos: filters.scope === "all" ? [...new Set([repo, ...repos])] : [repo],
    ...(filters.agent !== "any" ? { agent: filters.agent } : {}),
    ...(filters.role !== "any" ? { role: filters.role } : {}),
    ...(filters.range !== "any" ? { from_ms: minute - RANGE_MS[filters.range] } : {}),
    ...(cursor ? { cursor } : {}),
  };
}

export function filtered(filters: SearchFilters): boolean {
  return filters.role !== "any" || filters.agent !== "any" || filters.range !== "any";
}

/** Where message `n` of a session sits in the turns a transcript holds; null when it was left out. */
export function turnAt(n: number | undefined, omitted: number, turns: number): number | null {
  if (n === undefined) return null;
  const i = n - omitted;
  return i >= 0 && i < turns ? i : null;
}
