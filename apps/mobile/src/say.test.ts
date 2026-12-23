import type { FeatureView, Say, StageView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import stageSource from "../../../crates/tl-core/src/stage.rs?raw";
import runEndSource from "../../../crates/tl-core/src/run_end.rs?raw";
import companionSource from "../../../crates/tl-core/src/companion.rs?raw";
import workerSource from "../public/sw.js?raw";
import { errorText, sayText, statusText } from "./say";

const say = (code: string, vars: Record<string, string> = {}): Say => ({ code, vars });
const stage = (id: StageView["id"], status: StageView["status"], s: Say): StageView => ({ id, status, note: "daemon text in the Mac's language", say: s });

describe("daemon sentences in the phone's language", () => {
  it("writes stage notes from their code, with plurals", () => {
    expect(sayText(say("build_working", { agent: "Codex" }), "en")).toBe("Codex working");
    expect(sayText(say("build_working", { agent: "Codex" }), "ko")).toBe("Codex 작업 중");
    expect(sayText(say("files_changed", { n: "1" }), "en")).toBe("1 file changed");
    expect(sayText(say("files_changed", { n: "3" }), "en")).toBe("3 files changed");
    expect(sayText(say("spec_questions", { n: "2" }), "ko")).toBe("질문 2개 답변 필요");
    expect(sayText(say("something_new"), "en")).toBe("");
  });

  it("shows the first stage still to do, ignoring the Mac's own text", () => {
    const f = {
      stages: [stage("spec", "done", say("spec_approved")), stage("design", "skipped", say("design_skipped")), stage("build", "needs_you", say("build_permission"))],
      status_line: "에이전트에게 권한이 필요해요",
    } as unknown as FeatureView;
    expect(statusText(f, "en")).toBe("The agent needs permission");
    expect(statusText({ stages: [] } as unknown as FeatureView, "en")).toBe("");
  });

  it("turns the phone server's error codes into copy and leaves daemon text alone", () => {
    expect(errorText("unknown_repo", "en")).toBe("This repository isn’t open on the Mac.");
    expect(errorText("not_from_phone", "ko")).toBe("Mac에서만 할 수 있어요.");
    expect(errorText("Approve the spec first.", "ko")).toBe("Approve the spec first.");
  });
});

const worker = (language: string) => {
  const fake = { addEventListener: () => undefined, navigator: { language } };
  return new Function("self", `${workerSource}; return sayText;`)(fake) as (s: Say) => string;
};

describe("notifications", () => {
  it("are written by the phone from the code the daemon sends", () => {
    expect(worker("ko-KR")(say("blocked", { what: "npm install" }))).toBe("npm install 실행 권한 요청");
    expect(worker("en-US")(say("run_done"))).toBe("The agent finished. Take a look.");
    expect(worker("en-US")(say("spec_questions", { n: "1" }))).toBe("The agent asked 1 question about the spec.");
    expect(worker("en-US")(say("unknown"))).toBe("");
  });

  it("use the language the phone subscribed with over the worker's own", () => {
    const write = worker("ko-KR") as (s: Say, lang?: string) => string;
    expect(write(say("run_failed"), "en")).toBe("The agent’s run failed.");
    expect(write(say("run_failed"), "")).toBe("에이전트 작업 실패");
  });
});

describe("every code the daemon sends has phone copy", () => {
  const codes = (src: string) => [...src.matchAll(/Say::new\("(\w+)"\)/g)].map((m) => m[1] ?? "");

  it("for how a run ended, in stage notes and notifications", () => {
    const ended = [...runEndSource.matchAll(/=> "((?:build|run)_\w+)"/g)].map((m) => m[1] ?? "");
    expect(ended).toEqual(expect.arrayContaining(["build_failed", "build_stopped", "build_interrupted", "build_ended", "run_failed", "run_interrupted", "run_ended"]));
    const fns = [worker("ko-KR"), worker("en-US")];
    const missing = ended.filter((c) => (c.startsWith("build_") ? c !== "build_finished" && (!sayText(say(c), "ko") || !sayText(say(c), "en")) : fns.some((f) => !f(say(c)))));
    expect(missing).toEqual([]);
    for (const c of ended.filter((c) => !c.endsWith("_failed") && c !== "build_finished")) expect(`${c.startsWith("build_") ? `${sayText(say(c), "ko")} ${sayText(say(c), "en")}` : fns.map((f) => f(say(c))).join(" ")}`).not.toMatch(/fail|실패/i);
  });

  it("for stage notes", () => {
    const missing = codes(stageSource).filter((c) => !sayText(say(c, { n: "2", agent: "A", key: "B", target: "main" }), "ko") || !sayText(say(c, { n: "2" }), "en"));
    expect(missing).toEqual([]);
  });

  it("for notifications", () => {
    const fns = [worker("ko-KR"), worker("en-US")];
    const all = [...codes(companionSource), "test"];
    expect(worker("en-US")(say("auto_files", { n: "1" }))).toBe("Done · 1 file");
    expect(worker("en-US")(say("designs_ready", { n: "2" }))).toBe("2 designs are ready to pick.");
    expect(all.length).toBeGreaterThan(5);
    expect(all.filter((c) => fns.some((f) => !f(say(c))))).toEqual([]);
  });
});
