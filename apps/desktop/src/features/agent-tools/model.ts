import type { HubAgent, HubServer, HubSkill } from "@threadline/api-client";

/** Splits a typed command line into the program and its arguments, honouring quotes. */
export function splitCommand(line: string): { command: string; args: string[] } {
  const words: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let has = false;
  for (const c of line.trim()) {
    if (quote) {
      if (c === quote) quote = null;
      else cur += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      has = true;
    } else if (/\s/.test(c)) {
      if (cur || has) words.push(cur);
      cur = "";
      has = false;
    } else cur += c;
  }
  if (cur || has) words.push(cur);
  return { command: words[0] ?? "", args: words.slice(1) };
}

const SECRET_WORDS = ["KEY", "SECRET", "TOKEN", "PASSWORD", "PASSWD", "PWD", "DSN", "PRIVATE", "CREDENTIAL", "AUTH", "SESSION", "COOKIE", "SALT", "SIGNATURE", "CERT"];

/** The same guess the background service makes; people can change it per variable. */
export function looksSecret(name: string): boolean {
  const n = name.toUpperCase();
  return SECRET_WORDS.some((w) => n.includes(w)) || (n.endsWith("_URL") && ["DATABASE", "DB_", "REDIS", "MONGO", "POSTGRES", "MYSQL", "AMQP"].some((w) => n.includes(w)));
}

export const validServerName = (name: string) => /^[A-Za-z0-9._-]{1,64}$/.test(name.trim()) && name.trim() !== "threadline";

/** What a server runs, in one line. */
export function serverLine(s: HubServer): string {
  return s.url ?? [s.command ?? "", ...s.args].join(" ").trim();
}

/** Agents shown as matrix columns: installed ones, Claude Code and Codex first. */
export function columns(agents: HubAgent[]): HubAgent[] {
  const rank = (a: HubAgent) => (a.id === "claude_code" ? 0 : a.id === "codex" ? 1 : 2);
  return agents.filter((a) => a.found).sort((a, b) => rank(a) - rank(b));
}

/** For a cell: add copies the server from an agent that has it; remove takes it out of this one. */
export function cellChange(server: HubServer, agent: HubAgent): { remove: boolean; copyFrom?: string } | null {
  if (server.scope !== "user" || server.ours) return null;
  if (server.agents.includes(agent.id)) return { remove: true };
  if (server.url && !agent.http) return null;
  return { remove: false, copyFrom: server.agents[0] };
}

export type SkillGroup = { key: string; agent: string; scope: string; skills: HubSkill[] };

export function skillGroups(skills: HubSkill[]): SkillGroup[] {
  const groups = new Map<string, SkillGroup>();
  for (const s of skills) {
    const key = `${s.agent}:${s.scope}`;
    const g = groups.get(key) ?? { key, agent: s.agent, scope: s.scope, skills: [] };
    g.skills.push(s);
    groups.set(key, g);
  }
  const order = ["claude_code:user", "claude_code:project", "codex:user", "codex:project"];
  return [...groups.values()].sort((a, b) => order.indexOf(a.key) - order.indexOf(b.key));
}

export type DiffLine = { kind: "add" | "del" | "ctx" | "hunk"; text: string };

export function diffLines(diff: string): DiffLine[] {
  return diff
    .split("\n")
    .filter((l, i, all) => l !== "" || i < all.length - 1)
    .map((l) => (l.startsWith("@@") ? { kind: "hunk", text: l } : l.startsWith("+") ? { kind: "add", text: l.slice(1) } : l.startsWith("-") ? { kind: "del", text: l.slice(1) } : { kind: "ctx", text: l.slice(1) }));
}
