import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../shared/i18n";
import { message } from "./notify";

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
});
