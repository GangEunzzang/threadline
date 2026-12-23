import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../shared/i18n";
import { message, pingKindOf, quietNow } from "./notify";

const ev = (kind: EventKind): Event => ({ seq: 1, feature_id: "FEAT-1", at_ms: 0, v: 1, kind });

describe("notifications", () => {
  it("speak up when the agent waits on you and when the pull request changes", () => {
    useLang.getState().setPref("en");
    expect(message(ev({ type: "agent_asked", run_id: "r", question: "Keep the old route?" }))).toBe("The agent asked: Keep the old route?");
    expect(message(ev({ type: "tool_refused", run_id: "r", tool: "Bash", target: "npm publish", rule: "Bash(npm publish:*)" }))).toBe("The agent needs permission to run npm publish.");
    expect(message(ev({ type: "pr_checks", url: "u", commit: "c", failing: ["rust", "web"] }))).toBe("CI checks failed on the pull request: rust, web.");
    expect(message(ev({ type: "pr_checks", url: "u", commit: "c", failing: [] }))).toBeNull();
    expect(message(ev({ type: "pr_merged", url: "u" }))).toBe("Pull request merged. The feature is shipped.");
  });

  it("sorts moments into the kinds Settings can turn off, and keeps quiet hours", () => {
    expect(pingKindOf(ev({ type: "agent_asked", run_id: "r", question: "?" }))).toBe("question");
    expect(pingKindOf(ev({ type: "pr_checks", url: "u", commit: "c", failing: ["web"] }))).toBe("failed");
    expect(pingKindOf(ev({ type: "pr_merged", url: "u" }))).toBeNull();
    const at = (h: number, m = 0) => new Date(2026, 0, 1, h, m);
    const night = { quiet: { from: 22 * 60, to: 7 * 60 } };
    expect(quietNow(night, at(23))).toBe(true);
    expect(quietNow(night, at(6, 59))).toBe(true);
    expect(quietNow(night, at(7))).toBe(false);
    expect(quietNow({ quiet: null }, at(23))).toBe(false);
  });
});

describe("a run that ended", () => {
  const ended = (ok: boolean, end?: "failed" | "stopped" | "interrupted") => ev({ type: "run_finished", run_id: "FEAT-1-run-2", ok, summary: null, duration_ms: 1, cost_usd: null, ...(end ? { end } : {}) });
  it("notifies a failure as one, stays quiet about a run you stopped, and never calls an old event a failure", () => {
    useLang.setState({ lang: "en" });
    expect([message(ended(false, "failed")), pingKindOf(ended(false, "failed"))]).toEqual(["The agent’s run failed.", "failed"]);
    expect([message(ended(false, "stopped")), pingKindOf(ended(false, "stopped"))]).toEqual([null, null]);
    expect(message(ended(false, "interrupted"))).toBe("Threadline stopped the agent’s run.");
    expect(message(ended(false))).toBe("The agent’s run ended early.");
    expect(message(ended(true))).toBe("The agent finished. Take a look.");
  });
});
