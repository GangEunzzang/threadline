import type { WorkerView, WorkersView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { activityOf, anyRunning, counts, firstAsking, firstGate, firstFailedCheck, groups, needsCheckAttention, shownState, taskBody, toneOf, verbOf, workerElapsed, workerLine } from "./model";

function worker(id: string, over: Partial<WorkerView> = {}): WorkerView {
  return { id, title: "API", agent: "codex", state: "working", task: "API\n\nAdd the redeem endpoint", said: null, question: null, gate: null, files: 0, added: 0, removed: 0, folder: null, branch: null, parent: null, depth: 1, after: [], activity: [], started_ms: null, duration_ms: null, check_running: null, check_failed: null, screen_running: null, screen_result: null, read_only: false, input_from: null, input: null, output: null, updated_ms: 1, ...over };
}

const view = (workers: WorkerView[]): WorkersView => ({ lead: worker("FEAT-1", { title: "Gift cards", task: "Gift cards", agent: "claude_code", state: "done" }), workers, log: [], mail: [] });

describe("orchestration model", () => {
  it("maps states to the app's state colors", () => {
    expect(toneOf("working")).toBe("run");
    expect(toneOf("needs_you")).toBe("you");
    expect(toneOf("done")).toBe("ok");
    expect(toneOf("failed")).toBe("bad");
    expect(toneOf("queued")).toBe("idle");
  });

  it("answers the worker that has waited longest", () => {
    const v = view([worker("FEAT-2"), worker("FEAT-3", { state: "needs_you", question: "Which field?", updated_ms: 9 }), worker("FEAT-4", { state: "needs_you", question: "Red?", updated_ms: 5 })]);
    expect(firstAsking(v)?.id).toBe("FEAT-4");
    expect(counts(v)).toEqual({ working: 1, asking: 2, done: 0 });
    expect(anyRunning(v)).toBe(true);
    expect(firstAsking(view([worker("FEAT-2", { state: "done" })]))).toBeNull();
    expect(anyRunning(view([worker("FEAT-2", { state: "done" })]))).toBe(false);
  });

  it("decides first on the gate that has waited longest, the lead's included", () => {
    const gate = (at_ms: number) => ({ seq: at_ms, question: "Drop the column?", options: ["Drop", "Keep"], at_ms });
    const v = view([worker("FEAT-2", { gate: gate(9) }), worker("FEAT-3")]);
    expect(firstGate(v)?.id).toBe("FEAT-2");
    expect(firstGate({ ...v, lead: { ...v.lead, gate: gate(3) } })?.id).toBe("FEAT-1");
    expect(firstGate(view([worker("FEAT-2")]))).toBeNull();
    expect(counts(view([worker("FEAT-2", { state: "needs_you", gate: gate(1) })])).asking).toBe(0);
  });

  it("keeps nested workers with the top-level worker above them", () => {
    const tree = [worker("FEAT-2"), worker("FEAT-5", { depth: 2 }), worker("FEAT-6", { depth: 3 }), worker("FEAT-3"), worker("FEAT-4", { depth: 2 })];
    expect(groups(tree).map((g) => g.map((w) => w.id))).toEqual([["FEAT-2", "FEAT-5", "FEAT-6"], ["FEAT-3", "FEAT-4"]]);
    expect(groups([])).toEqual([]);
    expect(toneOf("waiting")).toBe("idle");
  });

  it("shows the question, else the reply, else the task without its title", () => {
    expect(workerLine(worker("FEAT-2"))).toBe("Add the redeem endpoint");
    expect(workerLine(worker("FEAT-2", { said: "\nAdded it.\nAll tests pass." }))).toBe("Added it.");
    expect(workerLine(worker("FEAT-2", { said: "Added it.", question: "Same field?" }))).toBe("Same field?");
    expect(taskBody(worker("FEAT-2", { task: "Only a task" }))).toBe("Only a task");
  });

  it("words tool calls as read, edited, ran and searched", () => {
    expect(["Read", "Edit", "MultiEdit", "Write", "apply_patch", "Bash", "exec_command", "Grep", "Glob", "TodoWrite"].map((tool) => verbOf({ tool }))).toEqual(
      ["read", "edit", "edit", "edit", "edit", "run", "run", "search", "search", "other"],
    );
  });

  it("times the current run, else the last one", () => {
    expect(workerElapsed(worker("FEAT-2", { started_ms: 1_000 }), 248_000)).toBe("04:07");
    expect(workerElapsed(worker("FEAT-2", { state: "done", started_ms: 1_000, duration_ms: 3_725_000 }), 9e9)).toBe("1:02:05");
    expect(workerElapsed(worker("FEAT-2", { started_ms: null }), 5)).toBe("");
  });

  it("raises the first failed check that isn't being rerun", () => {
    const screen = { screen: "home", name: "Checkout", run: "r1", passed: false, steps: 2, steps_passed: 1, auto: false, at_ms: 1, stale: false };
    const failing = worker("FEAT-3", { state: "done", screen_result: screen });
    expect(needsCheckAttention(failing)).toBe(true);
    expect(shownState(failing)).toBe("failed");
    expect(shownState({ ...failing, screen_running: "Checkout" })).toBe("working");
    expect(firstFailedCheck(view([worker("FEAT-2", { state: "done", check_failed: null }), failing]))?.id).toBe("FEAT-3");
    expect(firstFailedCheck(view([{ ...failing, screen_result: { ...screen, passed: true } }]))).toBeNull();
    expect(needsCheckAttention(worker("FEAT-4", { check_failed: "npm test", check_running: "npm test" }))).toBe(false);
    const from = (commit: string) => ({ worker: "FEAT-2", run_id: "FEAT-2#3", commit, files: [] });
    const retested = worker("FEAT-5", { state: "working", input: from("bbb") });
    expect(firstFailedCheck(view([{ ...failing, input: from("aaa") }, retested]))).toBeNull();
    expect(firstFailedCheck(view([{ ...failing, input: from("aaa") }, { ...retested, state: "failed" }]))?.id).toBe("FEAT-3");
  });

  it("merges the log and tool calls newest first", () => {
    const v = view([worker("FEAT-2", { activity: [{ at_ms: 30, seq: 9, tool: "Edit", target: "a.ts" }, { at_ms: 10, seq: 7, tool: "Read", target: "b.ts" }] })]);
    v.log = [{ at_ms: 20, kind: "started", worker: "FEAT-2", text: "API", reason: null }];
    expect(activityOf(v).map((a) => [a.at, a.who.id, a.tool?.tool ?? a.line?.kind])).toEqual([[30, "FEAT-2", "Edit"], [20, "FEAT-2", "started"], [10, "FEAT-2", "Read"]]);
  });
});
