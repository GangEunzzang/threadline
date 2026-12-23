import type { RunRecord } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { byWeek, gapSummary, gapText, money, spent, tokens, total, weekOf } from "./runCost";

const run = (over: Partial<RunRecord>): RunRecord =>
  ({ feature: "FEAT-1", title: "t", agent: "codex", purpose: "build", started_ms: 0, duration_ms: 60_000, cost_usd: null, ok: true, model: null, input_tokens: null, cached_input_tokens: null, output_tokens: null, cost_source: null, gap: null, retry: false, ...over }) as RunRecord;

describe("run cost", () => {
  it("adds up runs, retries, tokens and cost", () => {
    const t = total([run({ input_tokens: 1000, output_tokens: 50, cost_usd: 0.5 }), run({ retry: true, ok: false, gap: "ended" }), run({ ok: null, duration_ms: null, gap: "running" })]);
    expect(t).toMatchObject({ runs: 3, retries: 1, ms: 120_000, input: 1000, output: 50, cost: 0.5, priced: 1, counted: 1, finished: 2 });
  });

  it("writes small and large numbers compactly", () => {
    expect([tokens(950), tokens(1234), tokens(182_000), tokens(2_500_000)]).toEqual(["950", "1.2k", "182k", "2.50M"]);
    expect([money(0), money(0.004), money(1.836), money(240)]).toEqual(["$0", "<$0.01", "$1.84", "$240"]);
    expect([money(1122.08), money(1122.08, true), money(240, true)]).toEqual(["$1,122", "$1,122.08", "$240.00"]);
    expect([spent(300), spent(4000), spent(724_000), spent(7_500_000)]).toEqual(["under 1s", "4s", "12m 4s", "2h 5m"]);
  });

  it("says why there is no cost", () => {
    expect(gapText(run({ agent: "gemini", gap: "no_tokens" }))).toBe("Gemini CLI doesn’t report tokens, so only time is shown.");
    expect(gapText(run({ gap: "no_price" }))).toBe("Codex didn’t name its model, so the cost can’t be estimated.");
    expect(gapText(run({ gap: "no_price", model: "llama-3" }))).toBe("No price for llama-3 in the price table.");
    expect(gapSummary([run({ cost_usd: 1 }), run({ gap: "ended" }), run({ gap: "ended" })])).toBe("2 runs have no cost: The run ended before Codex reported tokens.");
    expect(gapSummary([run({ gap: "no_price" }), run({ gap: "ended" })])).toBe("2 runs have no cost: Codex didn’t name its model, so the cost can’t be estimated. The run ended before Codex reported tokens.");
    expect(gapSummary([run({ cost_usd: 1 })])).toBeNull();
  });

  it("groups by the Monday of each week", () => {
    const wed = new Date(2026, 11, 16, 15).getTime();
    expect(new Date(weekOf(wed)).getDay()).toBe(1);
    expect(new Date(weekOf(new Date(2026, 11, 20, 23).getTime())).getDate()).toBe(14);
    const weeks = byWeek([run({ started_ms: wed }), run({ started_ms: wed - 7 * 86_400_000 }), run({ started_ms: wed + 3_600_000 })]);
    expect(weeks.map((w) => w.total.runs)).toEqual([2, 1]);
  });
});
