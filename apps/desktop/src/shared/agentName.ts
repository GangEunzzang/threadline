const KNOWN: Record<string, string> = {
  claude_code: "Claude Code",
  claude: "Claude Code",
  codex: "Codex",
  gemini: "Gemini CLI",
  opencode: "OpenCode",
  aider: "Aider",
  cursor: "Cursor Agent",
  amp: "Amp",
  qwen: "Qwen Code",
  goose: "Goose",
  copilot: "Copilot CLI",
  crush: "Crush",
  threadline: "Threadline",
};

const seen = new Map<string, string>();

/** Keeps the names the background service reported, so agents people added show their own name. */
export function rememberAgentNames(list: { agent: string; label: string }[]) {
  for (const a of list) seen.set(a.agent, a.label);
}

export function agentName(id: string): string {
  return seen.get(id) ?? KNOWN[id] ?? id;
}
