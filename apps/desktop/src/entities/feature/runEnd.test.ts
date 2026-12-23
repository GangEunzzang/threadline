import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { runEndOf, runEndOfStage, runEndText, runEndTone, workFailed, type RunEndForm } from "./runEnd";

const FORMS: RunEndForm[] = ["state", "line", "head", "badge", "notify", "build"];

describe("how a run ended", () => {
  it("reads the reason, and never guesses a failure from ok alone", () => {
    expect(runEndOf({ ok: false, end: "stopped" })).toBe("stopped");
    expect(runEndOf({ ok: false })).toBe("unknown");
    expect(runEndOf({ ok: false, end: null })).toBe("unknown");
    expect(runEndOf({ ok: true })).toBe("finished");
    expect(runEndOf({ ok: null })).toBeNull();
    expect(runEndOf(null)).toBeNull();
  });

  it("calls only a failure a failure, in both languages and every form", () => {
    for (const lang of ["en", "ko"] as const) {
      useLang.setState({ lang });
      for (const form of FORMS) {
        expect(runEndText("failed", form, { agent: "Claude Code", time: "19s" })).toMatch(/fail|실패/i);
        for (const end of ["stopped", "interrupted", "unknown"] as const) expect(runEndText(end, form, { agent: "Claude Code", time: "19s" })).not.toMatch(/fail|실패/i);
      }
    }
    useLang.setState({ lang: "en" });
    expect(runEndText("stopped", "state")).toBe("You stopped the last run");
    expect(runEndText("unknown", "line")).toBe("The run ended early.");
    expect(runEndText("failed", "head", { agent: "Codex", time: "19s" })).toBe("Codex · failed after 19s");
  });

  it("counts a build as failed only when its run failed", () => {
    expect(workFailed({ ok: false, kind: "build", end: "failed" })).toBe(true);
    expect(workFailed({ ok: false, kind: "build", end: "interrupted" })).toBe(false);
    expect(workFailed({ ok: false, kind: "build" })).toBe(false);
    expect(workFailed({ ok: false, kind: "checks" })).toBe(true);
    expect(workFailed({ ok: true, kind: "build", end: "finished" })).toBe(false);
  });

  it("is red only for a failure, and maps the stage codes", () => {
    expect([runEndTone("failed"), runEndTone("stopped"), runEndTone("interrupted"), runEndTone("unknown"), runEndTone("finished"), runEndTone(null)]).toEqual(["bad", "neutral", "neutral", "neutral", "ok", "neutral"]);
    expect([runEndOfStage("build_failed"), runEndOfStage("build_stopped"), runEndOfStage("build_interrupted"), runEndOfStage("build_ended"), runEndOfStage("limit_hit"), runEndOfStage(undefined)]).toEqual(["failed", "stopped", "interrupted", "unknown", null, null]);
  });
});
