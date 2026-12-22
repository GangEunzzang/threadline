import type { SessionRow } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { filterRows, filtered, folderOf, NO_FILTERS, placeOf, searchParams, turnAt } from "./model";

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

  it("asks for one repository or every one in the sidebar", () => {
    const now = 1_797_000_030_000;
    expect(searchParams("  free shipping ", NO_FILTERS, "/r/shop", ["/r/shop", "/r/api"], now)).toEqual({ query: "free shipping", repos: ["/r/shop"] });
    const all = searchParams("x", { scope: "all", role: "user", agent: "codex", range: "week" }, "/r/shop", ["/r/api", "/r/shop"], now, "o20");
    expect(all).toEqual({ query: "x", repos: ["/r/shop", "/r/api"], agent: "codex", role: "user", from_ms: 1_797_000_000_000 - 7 * 86_400_000, cursor: "o20" });
    expect(searchParams("x", { ...NO_FILTERS, range: "day" }, "/r", [], now + 20_000).from_ms).toBe(searchParams("x", { ...NO_FILTERS, range: "day" }, "/r", [], now).from_ms);
  });

  it("knows when filters narrow a search", () => {
    expect(filtered(NO_FILTERS)).toBe(false);
    expect(filtered({ ...NO_FILTERS, scope: "all" })).toBe(false);
    expect(filtered({ ...NO_FILTERS, role: "tool" })).toBe(true);
  });

  it("finds a message among the turns a transcript holds", () => {
    expect(turnAt(5, 0, 10)).toBe(5);
    expect(turnAt(305, 300, 20)).toBe(5);
    expect(turnAt(5, 300, 20)).toBeNull();
    expect(turnAt(40, 0, 10)).toBeNull();
    expect(turnAt(undefined, 0, 10)).toBeNull();
  });
});
