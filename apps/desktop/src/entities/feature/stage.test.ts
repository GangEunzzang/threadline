import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { statusOf } from "./stage";

const feature = (statuses: Record<string, string>, extra: Partial<FeatureView> = {}) =>
  ({
    group: "in_progress",
    stages: ["spec", "design", "build", "qa", "ship"].map((id) => ({ id, status: statuses[id] ?? "waiting", note: "" })),
    ...extra,
  }) as unknown as FeatureView;

describe("statusOf", () => {
  it("fills with the stages passed and says whose turn it is", () => {
    expect(statusOf(feature({}))).toEqual({ state: "waiting", progress: 0 });
    expect(statusOf(feature({ spec: "needs_you" }))).toEqual({ state: "needs_you", progress: 0.125 });
    expect(statusOf(feature({ spec: "done", design: "skipped", build: "active" }))).toEqual({ state: "active", progress: 0.4 });
    expect(statusOf(feature({ spec: "done", design: "done", build: "done", qa: "failed" }))).toEqual({ state: "failed", progress: 0.6 });
  });

  it("is done once shipped or every stage is through", () => {
    expect(statusOf(feature({}, { group: "shipped" }))).toEqual({ state: "done", progress: 1 });
    expect(statusOf(feature({ spec: "done", design: "skipped", build: "done", qa: "done", ship: "done" }))).toEqual({ state: "done", progress: 1 });
  });
});
