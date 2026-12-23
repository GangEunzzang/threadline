import type { LimitWindow, UsageReport } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { resetTime } from "../../shared/time";
import { headline, level, notStarted } from "./usage";

const w = (kind: LimitWindow["kind"], used: number, resets: number | null, scope: string | null = null): LimitWindow => ({
  kind,
  scope,
  used_percent: used,
  resets_ms: resets,
  minutes: kind === "five_hour" ? 300 : 10080,
});

const report = (windows: LimitWindow[], status: UsageReport["status"] = "ok"): UsageReport => ({
  agent: "claude_code",
  status,
  windows,
  plan: "Max 20x",
  source: "account",
  checked_ms: 0,
  detail: null,
});

describe("usage", () => {
  it("shows the five-hour and plan-wide weekly windows in the compact view", () => {
    const r = report([w("five_hour", 42, 1), w("weekly", 68, 2), w("weekly", 47, 2, "Fable")]);
    expect(headline(r).map((x) => x.kind)).toEqual(["five_hour", "weekly"]);
    expect(headline(report([], "api_key"))).toEqual([]);
    expect(headline(undefined)).toEqual([]);
  });

  it("names how close a window is to its limit", () => {
    expect([level(10), level(85), level(100)]).toEqual(["low", "high", "full"]);
    expect(notStarted(w("five_hour", 0, null))).toBe(true);
    expect(notStarted(w("five_hour", 0, 5))).toBe(false);
  });

  it("says when a limit resets on a 24-hour clock", () => {
    useLang.setState({ lang: "en" });
    const now = new Date(2026, 11, 9, 10, 0).getTime();
    expect(resetTime(new Date(2026, 11, 9, 14, 20).getTime(), now)).toBe("14:20");
    expect(resetTime(new Date(2026, 11, 11, 9, 0).getTime(), now)).toBe("Fri 09:00");
    useLang.setState({ lang: "ko" });
    expect(resetTime(new Date(2026, 11, 11, 9, 0).getTime(), now)).toBe("금요일 09:00");
    useLang.setState({ lang: "en" });
  });
});
