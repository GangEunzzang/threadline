import type { SessionRow } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { filterRows, filtered, folderOf, groupSame, modelLabel, NO_FILTERS, PAGE, placeOf, replyParts, searchParams, turnAt } from "./model";

const row = (agent: string, origin: string, cwd: string, feature: string | null = null): SessionRow => ({
  summary: { agent, id: `${agent}-${origin}`, title: "t", cwd, origin, branch: null, model: null, messages: 2, started_ms: 0, updated_ms: 0, system: null },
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
    expect(placeOf(row("codex", "codex_sdk_ts", "/r"))).toBe("script");
    expect(placeOf(row("codex", "orca_desktop", "/r"))).toBe("orca");
  });

  it("lists sessions that start the same as one line, where the newest was", () => {
    const named = (id: string, title: string, more: Partial<SessionRow["summary"]> = {}, feature: string | null = null): SessionRow => ({ ...row("claude_code", "cli", "/r", feature), summary: { ...row("claude_code", "cli", "/r").summary, id, title, ...more } });
    const rows = [named("a", "Is it safe?"), named("b", "Round the totals"), named("c", "Is it safe?"), named("d", "Is it safe?", { agent: "codex" }), named("e", ""), named("f", ""), named("g", "Is it safe?", {}, "FEAT-1"), named("h", "x", { system: "feature_step" }), named("i", "y", { system: "feature_step" })];
    const groups = groupSame(rows);
    expect(groups.map((g) => g.rows.map((r) => r.summary.id).join("+"))).toEqual(["a+c", "b", "d", "e", "f", "g", "h+i"]);
    expect(groups[0]?.key).toBe("claude_code:a");
    expect(groupSame(Array.from({ length: 120 }, (_, i) => named(`n${i}`, `Rule ${i}`))).length).toBeGreaterThan(PAGE);
  });

  it("keeps a tool's own runs out of the list until they are asked for", () => {
    const naming = row("claude_code", "sdk-cli", "/r");
    naming.summary.system = "naming";
    const rows = [row("claude_code", "cli", "/r"), naming];
    expect(filterRows(rows, "all", "any")).toHaveLength(1);
    expect(filterRows(rows, "all", "any", true)).toHaveLength(2);
  });

  it("names a model instead of printing its id", () => {
    expect(modelLabel("claude-opus-4-5-20251101")).toBe("Claude Opus 4.5");
    expect(modelLabel("gpt-5.5-codex")).toBe("GPT-5.5 Codex");
    expect(modelLabel("claude-fake")).toBe("Claude Fake");
    expect(modelLabel("o3")).toBe("o3");
  });

  it("folds a long code block or a reply that is only JSON, and leaves short code in the prose", () => {
    const ops = JSON.stringify(Array.from({ length: 12 }, (_, i) => ({ op: "rename", id: i })), null, 1);
    expect(replyParts(ops).map((p) => p.kind)).toEqual(["code"]);
    const mixed = replyParts(`Here are the proposals.\n\n\`\`\`json\n${ops}\n\`\`\`\n\nThat is all.`);
    expect(mixed.map((p) => p.kind)).toEqual(["text", "code", "text"]);
    expect(mixed[1]).toMatchObject({ lang: "json", lines: ops.split("\n").length });
    expect(replyParts("Run it:\n\n```sh\nnpm test\n```").map((p) => p.kind)).toEqual(["text"]);
    expect(replyParts("[see the note]").map((p) => p.kind)).toEqual(["text"]);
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
