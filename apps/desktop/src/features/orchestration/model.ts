import type { WorkerView, WorkersView, WorkState } from "@threadline/api-client";

export type Tone = "run" | "you" | "ok" | "bad" | "idle";

export function toneOf(state: WorkState): Tone {
  switch (state) {
    case "working":
      return "run";
    case "needs_you":
    case "paused":
      return "you";
    case "done":
      return "ok";
    case "failed":
      return "bad";
    case "queued":
    case "waiting":
      return "idle";
  }
}

export function agentName(agent: string | null): string {
  if (agent === "codex") return "Codex";
  if (agent === "claude_code") return "Claude Code";
  return agent ?? "";
}

/** The worker whose question waits longest, which the screen's one main button answers. */
export function firstAsking(view: WorkersView): WorkerView | null {
  return view.workers.filter((w) => w.state === "needs_you" && w.question).sort((a, b) => a.updated_ms - b.updated_ms)[0] ?? null;
}

export function counts(view: WorkersView): { working: number; asking: number; done: number } {
  const of = (s: WorkState) => view.workers.filter((w) => w.state === s).length;
  return { working: of("working"), asking: of("needs_you"), done: of("done") };
}

export function anyRunning(view: WorkersView): boolean {
  return view.lead.state === "working" || view.workers.some((w) => w.state === "working" || w.state === "needs_you" || w.state === "waiting");
}

/** The first line of what a worker should show under its name: its question, its last reply, else its task. */
export function workerLine(w: WorkerView): string {
  const text = w.question ?? w.said ?? taskBody(w);
  return text.split("\n").map((l) => l.trim()).find((l) => l.length > 0) ?? "";
}

/** Workers grouped under each of the lead's own workers; nested ones follow their own lead in order. */
export function groups(workers: WorkerView[]): WorkerView[][] {
  const out: WorkerView[][] = [];
  for (const w of workers) {
    const last = out[out.length - 1];
    if (w.depth <= 1 || !last) out.push([w]);
    else last.push(w);
  }
  return out;
}

/** The task without the title line it was started with. */
export function taskBody(w: WorkerView): string {
  const lines = w.task.split("\n");
  return lines[0]?.trim() === w.title.trim() && lines.length > 1 ? lines.slice(1).join("\n").trim() : w.task;
}
