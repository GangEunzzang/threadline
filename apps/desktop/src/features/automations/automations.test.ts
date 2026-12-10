import type { AutomationView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { lastRun, outcomeText, prNumber } from "./outcome";
import { describe as describeSchedule, describeWhen, parseSchedule, toCron } from "./schedule";
import { triggerText } from "./outcome";

useLang.getState().setPref("en");

describe("schedules", () => {
  it("round-trips every preset through cron", () => {
    for (const cron of ["15 * * * *", "0 2 * * *", "30 9 * * 1-5", "0 17 * * 5", "0 8 1 * *"]) {
      expect(toCron(parseSchedule(cron))).toBe(cron);
    }
    expect(parseSchedule("0 0 * * 7")).toMatchObject({ preset: "weekly", weekday: 0 });
    expect(parseSchedule("*/5 9-17 * * *").preset).toBe("custom");
    expect(parseSchedule("bad").preset).toBe("custom");
  });

  it("says when in words", () => {
    expect(describeSchedule("0 2 * * *")).toBe("Every day 02:00");
    expect(describeSchedule("0 8 * * 1")).toBe("Mondays 08:00");
    expect(describeSchedule("30 9 * * 1-5")).toBe("Weekdays 09:30");
    expect(describeSchedule("0 8 1 * *")).toBe("First of the month 08:00");
    expect(describeSchedule("5 * * * *")).toBe("Every hour at :05");
    expect(describeSchedule("* * * * *")).toBe("Every minute");
    expect(describeSchedule("*/10 * * * *")).toBe("Every 10 minutes");
    expect(describeSchedule("0 9-17/2 * * *")).toBe("0 9-17/2 * * *");
    useLang.getState().setPref("ko");
    expect(describeSchedule("0 17 * * 5")).toBe("매주 금요일 17:00");
    useLang.getState().setPref("en");
  });
});

describe("run outcomes", () => {
  it("reads like the list", () => {
    expect(outcomeText({ state: "done", pr: "https://github.com/a/b/pull/418", files: 3 })).toEqual({ text: "Opened PR #418", tone: "ok" });
    expect(outcomeText({ state: "done", pr: null, files: 0 }).text).toBe("Done · nothing to change");
    expect(outcomeText({ state: "done", pr: null, files: 1 }).text).toBe("Done · 1 file");
    expect(outcomeText({ state: "needs_you", checks_failed: true })).toEqual({ text: "Needs you · checks failed", tone: "you" });
    expect(outcomeText({ state: "failed", reason: "npm audit error\nstack…" }).text).toBe("Failed · npm audit error");
    expect(outcomeText({ state: "skipped", reason: "missed" }).text).toBe("Skipped · Mac was off or asleep");
    expect(outcomeText({ state: "waiting", reason: "busy", until_ms: null }).tone).toBe("quiet");
    expect(prNumber("https://example.test/x")).toBeNull();
  });

  it("shows paused unless a run still needs attention", () => {
    const view = (on: boolean, outcome: AutomationView["runs"][number]["outcome"] | null) =>
      ({
        on,
        runs: outcome ? [{ outcome, trigger: "scheduled" }] : [],
      }) as unknown as AutomationView;
    expect(lastRun(view(false, { state: "done", pr: null, files: 2 })).text).toBe("Paused");
    expect(lastRun(view(false, { state: "running" })).text).toBe("Running");
    expect(lastRun(view(true, null)).text).toBe("Not run yet");
  });
});

describe("event triggers", () => {
  it("say what sets them off", () => {
    expect(describeWhen({ when: "push", schedule: "", branch: null })).toBe("On push");
    expect(describeWhen({ when: "push", schedule: "", branch: "release" })).toBe("On push to release");
    expect(describeWhen({ when: "pull_request", schedule: "", branch: "main" })).toBe("On pull request into main");
    expect(describeWhen({ when: "schedule", schedule: "0 2 * * *" })).toBe("Every day 02:00");
    const run = (trigger: string, source: string | null) => ({ trigger, source }) as unknown as Parameters<typeof triggerText>[0];
    expect(triggerText(run("pull_request", "#9"))).toBe("PR #9");
    expect(triggerText(run("push", "abc1234"))).toBe("push abc1234");
    expect(triggerText(run("scheduled", null))).toBeNull();
  });
});
