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
  if (o.includes("orca")) return "orca";
  if (o.includes("sdk") || o === "codex_exec") return "script";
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

/** Sessions a tool started for itself (tidy suggestions, naming a chat) stay out unless `system` asks for them. */
export function filterRows(rows: SessionRow[], where: Where, agent: AgentFilter, system = false): SessionRow[] {
  return rows.filter((r) => (system || !r.summary.system) && (where === "all" || (where === "threadline") === r.started_here) && (agent === "any" || r.summary.agent === agent));
}

/** One line of the list: a session, or several that started with the same words. */
export type RowGroup = { key: string; rows: SessionRow[] };

/**
 * Sessions that start with the same words from the same agent are one line with a count, where the newest of them was.
 * A feature's chat is always its own line.
 */
export function groupSame(rows: SessionRow[]): RowGroup[] {
  const out: RowGroup[] = [];
  const at = new Map<string, RowGroup>();
  for (const r of rows) {
    const own = `${r.summary.agent}:${r.summary.id}`;
    const title = r.summary.title.trim();
    if (r.feature || (!title && !r.summary.system)) {
      out.push({ key: own, rows: [r] });
      continue;
    }
    const same = `${r.summary.agent}|${r.summary.system ?? ""}|${r.summary.system ? "" : title}`;
    const group = at.get(same);
    if (group) group.rows.push(r);
    else {
      const made = { key: own, rows: [r] };
      at.set(same, made);
      out.push(made);
    }
  }
  return out;
}

/** How many lines of the list are mounted before "Show n more". */
export const PAGE = 50;

/** A model id as a name: `claude-opus-4-5-20251101` reads "Claude Opus 4.5", `gpt-5.5-codex` reads "GPT-5.5 Codex". */
export function modelLabel(id: string): string {
  const parts = id.trim().replace(/[-@]\d{8}$/, "").replace(/\[.*\]$/, "").split("-").filter(Boolean);
  if (parts.length < 2) return id.trim();
  const word = (w: string) => (w.length <= 3 && !/\d/.test(w) ? w.toUpperCase() : w.charAt(0).toUpperCase() + w.slice(1));
  const out: string[] = [];
  for (const part of parts) {
    const last = out[out.length - 1];
    if (/^\d+$/.test(part) && last && /^\d+(\.\d+)*$/.test(last)) out[out.length - 1] = `${last}.${part}`;
    else if (/^\d/.test(part) && last && /^[A-Z]{2,3}$/.test(last)) out[out.length - 1] = `${last}-${part}`;
    else out.push(/^\d/.test(part) ? part : word(part));
  }
  return out.join(" ");
}

export type TextPart = { kind: "text"; text: string } | { kind: "code"; lang: string; text: string; lines: number };

/** More lines than this and a code block starts folded. */
export const FOLD_LINES = 8;

/** An agent's reply as prose and its long code blocks, so a wall of JSON folds away. A reply that is nothing but JSON is one block. */
export function replyParts(text: string): TextPart[] {
  const whole = text.trim();
  const code = (lang: string, body: string): TextPart => ({ kind: "code", lang, text: body, lines: body.split("\n").length });
  if (/^[[{]/.test(whole) && /[\]}]$/.test(whole)) {
    try {
      JSON.parse(whole);
      return [code("json", whole)];
    } catch {
      // Not JSON after all; it reads as prose.
    }
  }
  const out: TextPart[] = [];
  const fence = /^```([\w+-]*)[^\n]*\n([\s\S]*?)\n```[ \t]*$/gm;
  let at = 0;
  for (let m = fence.exec(text); m; m = fence.exec(text)) {
    const body = m[2] ?? "";
    if (body.split("\n").length <= FOLD_LINES) continue;
    if (text.slice(at, m.index).trim()) out.push({ kind: "text", text: text.slice(at, m.index) });
    out.push(code(m[1] ?? "", body));
    at = m.index + m[0].length;
  }
  if (text.slice(at).trim() || out.length === 0) out.push({ kind: "text", text: text.slice(at) });
  return out;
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
