import type { RunRecord } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { spend } from "./summary";

const run = (agent: string, started_ms: number, cost_usd: number | null) => ({ agent, started_ms, cost_usd }) as RunRecord;

describe("spend", () => {
  it("adds up today, this week and in total per agent", () => {
    const now = new Date(2026, 11, 8, 15).getTime();
    const s = spend([run("claude_code", now - 1000, 0.5), run("claude_code", now - 3 * 86_400_000, 1), run("claude_code", now - 30 * 86_400_000, 2), run("codex", now, null)], now);
    expect(s[0]).toEqual({ agent: "claude_code", runs: 3, today: 0.5, week: 1.5, total: 3.5 });
    expect(s[1]?.total).toBe(0);
  });
});
