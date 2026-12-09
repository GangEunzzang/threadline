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

/** The name of an agent from its id; agents people added show their id. */
export function agentName(id: string): string {
  return KNOWN[id] ?? id;
}
