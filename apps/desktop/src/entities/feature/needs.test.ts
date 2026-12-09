import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { needOf } from "./needs";

const feature = (statuses: Record<string, string>, extra: Partial<FeatureView> = {}) =>
  ({
    design: null,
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

  it("puts a question or permission the agent is waiting on ahead of later stages", () => {
    useLang.getState().setPref("en");
    const asked = needOf(feature({ spec: "done", design: "skipped", build: "active" }, { asked: { kind: "permission", text: "curl example.com", at_ms: 1 } }));
    expect(asked).toMatchObject({ kind: "decide", text: "The agent needs permission: curl example.com", chat: true });
    expect(needOf(feature({ spec: "done", design: "skipped", build: "done", qa: "done", ship: "failed" }))).toMatchObject({ kind: "failed", tab: "ship" });
  });
});
