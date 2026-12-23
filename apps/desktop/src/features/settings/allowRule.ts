export type AllowRule =
  | { kind: "prefix"; value: string }
  | { kind: "exact"; value: string }
  | { kind: "server"; server: string }
  | { kind: "tool"; server: string; tool: string }
  | { kind: "other"; tool: string; value: string | null };

/** What an always-allowed rule lets an agent do, so the row can say it in words instead of printing the rule. */
export function allowRule(rule: string): AllowRule {
  const mcp = /^mcp__([^_].*?)(?:__(.+))?$/.exec(rule);
  if (mcp) return mcp[2] ? { kind: "tool", server: mcp[1]!, tool: mcp[2] } : { kind: "server", server: mcp[1]! };
  const call = /^(\w+)\((.*)\)$/s.exec(rule);
  if (!call) return { kind: "other", tool: rule, value: null };
  const [, tool, inner] = call;
  if (tool !== "Bash") return { kind: "other", tool: tool!, value: inner || null };
  const prefix = /^(.*?):\*$/s.exec(inner!) ?? /^(.*?) \*$/s.exec(inner!);
  return prefix ? { kind: "prefix", value: prefix[1]! } : { kind: "exact", value: inner! };
}
