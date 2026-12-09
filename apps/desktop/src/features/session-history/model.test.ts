import type { SessionRow } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { filterRows, folderOf, placeOf } from "./model";

const row = (agent: string, origin: string, cwd: string, feature: string | null = null): SessionRow => ({
  summary: { agent, id: `${agent}-${origin}`, title: "t", cwd, origin, branch: null, model: null, messages: 2, started_ms: 0, updated_ms: 0 },
  feature,
  feature_title: feature ? "Coupons" : null,
  started_here: !!feature && origin.startsWith("sdk"),
  resumable: agent === "claude_code",
});

describe("session history", () => {
  it("says where a session started", () => {
    expect(placeOf(row("claude_code", "sdk-cli", "/r", "FEAT-1"))).toBe("threadline");
    expect(placeOf(row("claude_code", "cli", "/r"))).toBe("terminal");
    expect(placeOf(row("claude_code", "claude-vscode", "/r"))).toBe("vscode");
    expect(placeOf(row("codex", "codex_exec", "/r"))).toBe("script");
    expect(placeOf(row("codex", "something", "/r"))).toBe("other");
  });

  it("shows the folder relative to the repository, also when the system resolved /var to /private/var", () => {
    expect(folderOf(row("claude_code", "cli", "/r"), "/r")).toBe("");
    expect(folderOf(row("claude_code", "cli", "/r/.threadline/worktrees/FEAT-1"), "/r/")).toBe(".threadline/worktrees/FEAT-1");
    expect(folderOf(row("claude_code", "cli", "/private/var/x/api"), "/var/x")).toBe("api");
  });

  it("filters by where it started and by agent", () => {
    const rows = [row("claude_code", "sdk-cli", "/r", "FEAT-1"), row("claude_code", "cli", "/r"), row("codex", "codex_cli_rs", "/r")];
    expect(filterRows(rows, "threadline", "any")).toHaveLength(1);
    expect(filterRows(rows, "outside", "any")).toHaveLength(2);
    expect(filterRows(rows, "outside", "codex")).toHaveLength(1);
    expect(filterRows(rows, "all", "claude_code")).toHaveLength(2);
  });
});
