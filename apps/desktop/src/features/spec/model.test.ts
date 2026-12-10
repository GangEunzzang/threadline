import type { Event } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { diffLines, parseSpec, specVersions } from "./model";

const ev = (at: number, kind: object) => ({ seq: at, feature_id: "FEAT-1", at_ms: at, v: 1, kind }) as unknown as Event;

describe("spec model", () => {
  it("splits a spec into its title and filled sections", () => {
    const s = parseSpec("Coupons\nWhy it matters.\n\n## Done when\n- Applies\n\n## Out of scope\n- \n");
    expect(s).toEqual({ title: "Coupons", intro: "Why it matters.", sections: [{ heading: "Done when", body: "- Applies" }] });
  });

  it("keeps the request, the agent's draft, a burst of edits as one version, and marks the approved one", () => {
    const versions = specVersions([
      ev(1, { type: "feature_created", title: "Coupons", description: "Coupons" }),
      ev(2, { type: "run_started", purpose: "spec_review" }),
      ev(3, { type: "spec_edited", body: "Coupons\n\n## Problem\nA" }),
      ev(4, { type: "run_finished" }),
      ev(10_000, { type: "spec_edited", body: "Coupons\n\n## Problem\nAB" }),
      ev(20_000, { type: "spec_edited", body: "Coupons\n\n## Problem\nABC" }),
      ev(30_000, { type: "spec_approved" }),
    ]);
    expect(versions.map((v) => [v.n, v.by, v.approved])).toEqual([
      [1, "request", false],
      [2, "agent", false],
      [3, "person", true],
    ]);
    expect(versions[2]!.body).toContain("ABC");
  });

  it("lines up changed lines", () => {
    expect(diffLines("a\nb\nc", "a\nc\nd")).toEqual([
      { kind: "same", text: "a" },
      { kind: "remove", text: "b" },
      { kind: "same", text: "c" },
      { kind: "add", text: "d" },
    ]);
  });
});
