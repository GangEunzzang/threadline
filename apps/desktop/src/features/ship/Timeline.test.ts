import type { Event } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { steps } from "./Timeline";

useLang.getState().setPref("en");

const ev = (seq: number, kind: unknown) => ({ seq, at_ms: seq * 1000, feature_id: "FEAT-1", kind }) as unknown as Event;

describe("steps", () => {
  it("summarizes runs and keeps the milestones in order", () => {
    const list = steps([
      ev(1, { type: "feature_created" }),
      ev(2, { type: "spec_approved" }),
      ev(3, { type: "run_started", purpose: "build" }),
      ev(4, { type: "run_finished", cost_usd: 0.25 }),
      ev(5, { type: "run_started", purpose: "build" }),
      ev(6, { type: "run_finished", cost_usd: 0.5 }),
      ev(7, { type: "checks_finished", ok: true }),
    ]);
    expect(list.map((s) => s.text)).toEqual(["Feature created", "Spec approved", "Agent built it over 2 runs · $0.75", "Checks passed"]);
  });

  it("shows doc changes instead of agent runs for a docs update", () => {
    const list = steps([
      ev(1, { type: "feature_created" }),
      ev(2, { type: "docs_applied", source: "FEAT-1", path: "README.md" }),
      ev(3, { type: "run_started", purpose: "build", agent: "threadline" }),
      ev(4, { type: "qa_verified" }),
      ev(5, { type: "docs_applied", source: "FEAT-1", path: "docs/a.md" }),
      ev(6, { type: "run_started", purpose: "build", agent: "threadline" }),
      ev(7, { type: "qa_verified" }),
    ]);
    expect(list.map((s) => s.text)).toEqual([
      "Feature created",
      "Doc change to README.md added from FEAT-1",
      "Verified by hand",
      "Doc change to docs/a.md added from FEAT-1",
      "Verified by hand",
    ]);
  });
});
