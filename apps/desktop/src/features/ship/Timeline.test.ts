import type { Event, RunRecord } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { money, total } from "../../shared/runCost";
import { steps } from "./Timeline";

useLang.getState().setPref("en");

const ev = (seq: number, kind: unknown) => ({ seq, at_ms: seq * 1000, feature_id: "FEAT-1", kind }) as unknown as Event;

describe("steps", () => {
  const run = (started_ms: number, cost_usd: number, purpose = "build") => ({ feature: "FEAT-1", title: "Orders", agent: "claude_code", purpose, started_ms, duration_ms: 1000, cost_usd, ok: true, cost_source: "agent", retry: false }) as unknown as RunRecord;

  it("summarizes runs and keeps the milestones in order", () => {
    const list = steps(
      [ev(1, { type: "feature_created" }), ev(2, { type: "spec_approved" }), ev(3, { type: "run_started", purpose: "build" }), ev(4, { type: "run_finished", cost_usd: 0.25 }), ev(7, { type: "checks_finished", ok: true })],
      [run(3000, 0.25), run(5000, 0.5)],
    );
    expect(list.map((s) => s.text)).toEqual(["Feature created", "Spec approved", "Agent worked on it over 2 runs · $0.75", "Checks passed"]);
  });

  it("says what the usage line says when a run reported its end more than once", () => {
    const events = [
      ev(1, { type: "feature_created" }),
      ev(2, { type: "run_started", purpose: "spec_review", run_id: "r1" }),
      ev(3, { type: "run_finished", run_id: "r1", cost_usd: 1.45 }),
      ev(4, { type: "run_started", purpose: "build", run_id: "r2" }),
      ev(5, { type: "run_finished", run_id: "r2", cost_usd: 2.09 }),
      ev(6, { type: "run_started", purpose: "build", run_id: "r3" }),
      ev(7, { type: "run_finished", run_id: "r3", cost_usd: 2.4 }),
      ev(8, { type: "run_finished", run_id: "r3", cost_usd: 2.46 }),
      ev(9, { type: "run_finished", run_id: "r3", cost_usd: 2.63 }),
    ];
    const ledger = [run(2000, 1.45, "spec_review"), run(4000, 2.09), run(6000, 2.63)];
    const line = steps(events, ledger).find((s) => s.key === "runs")?.text;
    expect(line).toBe("Agent worked on it over 3 runs · $6.17");
    expect(line).toContain(`${total(ledger).runs} runs · ${money(total(ledger).cost)}`);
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
