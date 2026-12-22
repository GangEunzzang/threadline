import type { LogLine, WorkerActivity, WorkerView, WorkersView, WorkState } from "@threadline/api-client";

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
  return { working: of("working"), asking: view.workers.filter((w) => w.state === "needs_you" && !w.gate).length, done: of("done") };
}

export function anyRunning(view: WorkersView): boolean {
  return view.lead.state === "working" || view.workers.some((w) => w.state === "working" || w.state === "needs_you" || w.state === "waiting");
}

/** The first line of what a worker should show under its name: its question, its last reply, else its task. */
export function workerLine(w: WorkerView): string {
  const text = w.question ?? w.said ?? taskBody(w);
  return text.split("\n").map((l) => l.trim()).find((l) => l.length > 0) ?? "";
}

export type Verb = "read" | "edit" | "run" | "search" | "other";

/** What a tool call did, in the words the screen shows. */
export function verbOf({ tool }: Pick<WorkerActivity, "tool">): Verb {
  const name = tool.toLowerCase();
  if (/^(multi)?(edit|write)|patch|apply/.test(name)) return "edit";
  if (/read|view|open/.test(name)) return "read";
  if (/bash|exec|shell|terminal|command/.test(name)) return "run";
  if (/search|grep|glob|find|ls/.test(name)) return "search";
  return "other";
}

/** A check failed on the worker's current changes and nothing is rerunning it. */
export function needsCheckAttention(w: WorkerView): boolean {
  return !w.check_running && !w.screen_running && (!!w.check_failed || w.screen_result?.passed === false);
}

/** The first failed check that a newer run of the same test on an updated result hasn't replaced. */
export function firstFailedCheck(view: WorkersView): WorkerView | null {
  return view.workers.find((w, i) => w.state !== "working" && needsCheckAttention(w) && !view.workers.slice(i + 1).some((next) =>
    !!w.input && next.input?.worker === w.input.worker && next.input.commit !== w.input.commit && next.task === w.task && next.state !== "failed",
  )) ?? null;
}

/** The state the row shows: a running check counts as working, a failed one as failed. */
export function shownState(w: WorkerView): WorkState {
  if (w.screen_running || w.check_running) return "working";
  if (w.state === "done" && needsCheckAttention(w)) return "failed";
  return w.state;
}

/** How long the current run has gone on, or how long the last one took: `04:07`. */
export function workerElapsed(w: WorkerView, now: number): string {
  const ms = w.state === "working" && w.started_ms != null ? now - w.started_ms : w.duration_ms;
  if (ms == null) return "";
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(seconds / 3600);
  const mm = String(Math.floor((seconds % 3600) / 60)).padStart(2, "0");
  const ss = String(seconds % 60).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export type Activity = { key: string; at: number; who: WorkerView; line?: LogLine; tool?: WorkerActivity };

/** The lead's log and every worker's tool calls in one list, newest first. */
export function activityOf(view: WorkersView): Activity[] {
  const byId = new Map([view.lead, ...view.workers].map((w) => [w.id, w]));
  const lines: Activity[] = view.log.map((line, i) => ({ key: `log-${i}`, at: line.at_ms, who: (line.worker && byId.get(line.worker)) || view.lead, line }));
  const tools: Activity[] = [view.lead, ...view.workers].flatMap((w) => w.activity.map((tool) => ({ key: `${w.id}-${tool.seq}`, at: tool.at_ms, who: w, tool })));
  return [...lines, ...tools].sort((a, b) => b.at - a.at);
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

/** The lead or worker waiting longest on the person's decision. */
export function firstGate(view: WorkersView): WorkerView | null {
  return [view.lead, ...view.workers].filter((w) => w.gate).sort((a, b) => (a.gate?.at_ms ?? 0) - (b.gate?.at_ms ?? 0))[0] ?? null;
}
