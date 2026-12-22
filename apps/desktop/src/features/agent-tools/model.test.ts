import { describe, expect, it } from "vitest";
import type { HubAgent, HubServer, HubSkill } from "@threadline/api-client";
import { cellChange, columns, diffLines, looksSecret, skillGroups, splitCommand, validServerName } from "./model";

const agent = (id: string, found = true, http = true): HubAgent => ({ id, name: id, found, config: `/h/${id}`, skills: null, http, error: null });
const server = (over: Partial<HubServer> = {}): HubServer => ({ name: "docs", scope: "user", transport: "stdio", command: "npx", args: ["-y", "@acme/docs-mcp"], url: null, env: [], secrets: [], agents: ["codex"], differs: false, ours: false, ...over });

describe("agent tools model", () => {
  it("splits a command line with quotes", () => {
    expect(splitCommand(`npx -y "@acme/docs mcp" --dir '/a b'`)).toEqual({ command: "npx", args: ["-y", "@acme/docs mcp", "--dir", "/a b"] });
    expect(splitCommand("  ")).toEqual({ command: "", args: [] });
    expect(splitCommand(`run ""`)).toEqual({ command: "run", args: [""] });
  });

  it("guesses secrets and checks names", () => {
    expect(looksSecret("API_TOKEN")).toBe(true);
    expect(looksSecret("DATABASE_URL")).toBe(true);
    expect(looksSecret("REGION")).toBe(false);
    expect(validServerName("docs-mcp")).toBe(true);
    expect(validServerName("threadline")).toBe(false);
    expect(validServerName("a b")).toBe(false);
  });

  it("puts installed agents in columns, Claude Code and Codex first", () => {
    expect(columns([agent("cursor"), agent("gemini", false), agent("codex"), agent("claude_code")]).map((a) => a.id)).toEqual(["claude_code", "codex", "cursor"]);
  });

  it("offers to copy or remove per cell", () => {
    expect(cellChange(server(), agent("claude_code"))).toEqual({ remove: false, copyFrom: "codex" });
    expect(cellChange(server(), agent("codex"))).toEqual({ remove: true });
    expect(cellChange(server({ url: "https://x", transport: "http" }), agent("claude_desktop", true, false))).toBeNull();
    expect(cellChange(server({ scope: "project" }), agent("claude_code"))).toBeNull();
    expect(cellChange(server({ ours: true }), agent("claude_code"))).toBeNull();
  });

  it("groups skills by agent and place", () => {
    const s = (agent: string, scope: string, name: string): HubSkill => ({ name, description: "", agent, scope, path: `/${name}`, files: 1, scripts: 0 });
    expect(skillGroups([s("codex", "user", "a"), s("claude_code", "project", "b"), s("claude_code", "user", "c")]).map((g) => g.key)).toEqual(["claude_code:user", "claude_code:project", "codex:user"]);
  });

  it("reads a diff", () => {
    expect(diffLines("@@ line 3 @@\n a\n-b\n+c\n")).toEqual([
      { kind: "hunk", text: "@@ line 3 @@" },
      { kind: "ctx", text: "a" },
      { kind: "del", text: "b" },
      { kind: "add", text: "c" },
    ]);
  });
});
