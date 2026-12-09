import type { SessionRow } from "@threadline/api-client";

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
