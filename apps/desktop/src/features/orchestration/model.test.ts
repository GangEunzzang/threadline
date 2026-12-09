import type { WorkerView, WorkersView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { anyRunning, counts, firstAsking, groups, taskBody, toneOf, workerLine } from "./model";

function worker(id: string, over: Partial<WorkerView> = {}): WorkerView {
  return { id, title: "API", agent: "codex", state: "working", task: "API\n\nAdd the redeem endpoint", said: null, question: null, files: 0, added: 0, removed: 0, folder: null, branch: null, parent: null, depth: 1, after: [], updated_ms: 1, ...over };
}

const view = (workers: WorkerView[]): WorkersView => ({ lead: worker("FEAT-1", { title: "Gift cards", task: "Gift cards", agent: "claude_code", state: "done" }), workers, log: [] });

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
});
