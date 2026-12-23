import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { needOf } from "./needs";

const feature = (statuses: Record<string, string>, extra: Partial<FeatureView> = {}) =>
  ({
    design: null,
    questions: [],
    spec: "Title\n\n## Done when\n- It works",
    build_started: false,
    stages: ["spec", "design", "build", "qa", "ship"].map((id) => ({ id, status: statuses[id] ?? "waiting", note: "" })),
    ...extra,
  }) as unknown as FeatureView;

describe("needOf", () => {
  it("picks the earliest stage that needs you", () => {
    useLang.getState().setPref("en");
    expect(needOf(feature({ spec: "needs_you" }))?.tab).toBe("spec");
    expect(needOf(feature({ spec: "done", design: "needs_you" }))?.text).toBe("Design it, or skip to build");
    expect(needOf(feature({ spec: "done", design: "done", build: "done", qa: "failed" }))?.kind).toBe("failed");
    expect(needOf(feature({ spec: "done", design: "skipped", build: "done", qa: "done", ship: "needs_you" }))?.action).toBe("Ship it");
    expect(needOf(feature({ spec: "done", design: "done", build: "active" }))).toBeNull();
  });

  it("waits on you after a run you stopped, without calling it a failure", () => {
    useLang.getState().setPref("en");
    const build = (status: string, code: string) => {
      const f = feature({ spec: "done", design: "skipped", build: status }, { build_started: true });
      f.stages[2] = { ...f.stages[2]!, say: { code, vars: {} } };
      return needOf(f);
    };
    expect(build("needs_you", "build_stopped")).toMatchObject({ kind: "decide", text: "You stopped the last run", step: "Tell the agent how to go on", tab: "changes" });
    expect(build("needs_you", "build_interrupted")).toMatchObject({ kind: "decide", text: "Threadline stopped the last run" });
    expect(build("needs_you", "build_ended")).toMatchObject({ kind: "decide", text: "Last run ended early" });
    expect(build("failed", "build_failed")).toMatchObject({ kind: "failed", text: "Last run failed" });
    const limited = feature({ spec: "done", design: "skipped", build: "needs_you" }, { build_started: true, paused: { run_id: "r", resets_ms: null, resumes: false } as never });
    limited.stages[2] = { ...limited.stages[2]!, say: { code: "limit_hit", vars: {} } };
    expect(needOf(limited)).toMatchObject({ kind: "decide", text: "Hit the rate limit" });
  });

  it("doesn't say ready to ship while done-when items are open", () => {
    useLang.getState().setPref("en");
    const f = feature({ spec: "done", design: "skipped", build: "done", qa: "done", ship: "needs_you" });
    f.stages[4] = { ...f.stages[4]!, note: "2 of 3 done-when items met", say: { code: "ship_unmet", vars: { met: "2", total: "3" } } };
    expect(needOf(f)).toMatchObject({ kind: "decide", text: "2 of 3 done-when items met", action: "See what’s left", tab: "ship" });
  });

  it("asks nothing more once the feature has landed, unless it changed again", () => {
    useLang.getState().setPref("en");
    const merged = { method: "merge", stale: false, merged_ms: null, closed: false } as unknown as FeatureView["shipped"];
    expect(needOf(feature({ spec: "done", design: "done", build: "done", qa: "needs_you", ship: "done" }, { shipped: merged }))).toBeNull();
    expect(needOf(feature({ spec: "done", design: "done", build: "done", qa: "needs_you", ship: "needs_you" }, { shipped: { ...merged!, stale: true } }))?.tab).toBe("checks");
    const open = { ...merged!, method: "pull_request" } as FeatureView["shipped"];
    expect(needOf(feature({ spec: "done", design: "done", build: "done", qa: "needs_you", ship: "done" }, { shipped: open }))?.tab).toBe("checks");
  });

  it("puts a question or permission the agent is waiting on ahead of later stages", () => {
    useLang.getState().setPref("en");
    const asked = needOf(feature({ spec: "done", design: "skipped", build: "active" }, { asked: { kind: "permission", text: "curl example.com", at_ms: 1 } }));
    expect(asked).toMatchObject({ kind: "decide", text: "The agent needs permission: curl example.com", chat: true });
    expect(needOf(feature({ spec: "done", design: "skipped", build: "done", qa: "done", ship: "failed" }))).toMatchObject({ kind: "failed", tab: "ship" });
  });

  it("says what the spec is waiting on: answers, a draft, or approval", () => {
    useLang.getState().setPref("en");
    const q = (answer: string | null) => ({ id: "q", question: "Per size?", options: [], answer });
    expect(needOf(feature({ spec: "needs_you" }, { questions: [q(null), q(null)] } as Partial<FeatureView>))).toMatchObject({ text: "Answer the agent’s 2 questions", action: "Answer" });
    expect(needOf(feature({ spec: "needs_you" }, { questions: [q("Yes")] } as Partial<FeatureView>))).toMatchObject({ text: "Spec waiting for your approval", action: "Approve spec", approve: true });
    expect(needOf(feature({ spec: "needs_you" }, { reviewing: true } as Partial<FeatureView>))?.approve).toBeUndefined();
    expect(needOf(feature({ spec: "needs_you" }, { spec: "Dark mode" }))).toMatchObject({ text: "Only the request is written", action: "Write the spec" });
  });

  it("offers to start the build until the agent has been asked once", () => {
    useLang.getState().setPref("en");
    expect(needOf(feature({ spec: "done", design: "done", build: "needs_you" }))).toMatchObject({ action: "Start building", start: true });
    expect(needOf(feature({ spec: "done", design: "done", build: "needs_you" }, { build_started: true }))?.start).toBeUndefined();
  });
});
