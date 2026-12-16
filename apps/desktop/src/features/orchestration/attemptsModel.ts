import type { AttemptGroupView, AttemptView, Detection, UsageReport } from "@threadline/api-client";

export const MIN_ATTEMPTS = 2;
export const MAX_ATTEMPTS = 4;

export type Pick = { agent: string; model: string };

/** Installed agents that can build, in the order the person sees them. */
export function installed(agents: Detection[]): Detection[] {
  return agents.filter((a) => a.installed);
}

/** Two attempts to start with: one per installed agent when there are two, else the same agent twice. */
export function defaultPicks(agents: Detection[], blocked: Set<string> = new Set()): Pick[] {
  const ready = installed(agents).filter((a) => !blocked.has(a.agent));
  const first = ready[0]?.agent ?? installed(agents)[0]?.agent ?? "claude_code";
  const second = ready[1]?.agent ?? first;
  return [
    { agent: first, model: "" },
    { agent: second, model: "" },
  ];
}

/** Agents whose plan limit is used up right now. */
export function atLimit(reports: UsageReport[] | undefined, now: number): Set<string> {
  const out = new Set<string>();
  for (const r of reports ?? []) {
    if (r.windows.some((w) => w.used_percent >= 100 && (w.resets_ms == null || w.resets_ms > now))) out.add(r.agent);
  }
  return out;
}

/** The group still waiting for a pick, newest first in the view. */
export function openGroup(groups: AttemptGroupView[] | undefined): AttemptGroupView | null {
  return groups?.find((g) => !g.closed) ?? null;
}

export function settled(a: AttemptView): boolean {
  return a.state !== "working" && a.state !== "waiting";
}

/** Every attempt stopped and its checks are done, so they can be compared. */
export function allSettled(g: AttemptGroupView): boolean {
  return g.attempts.every((a) => settled(a) && !a.checks?.running);
}

/** An attempt can win once it stopped and has a build to take. */
export function canKeep(a: AttemptView): boolean {
  return settled(a) && a.state !== "queued" && a.folder_exists;
}

export function recommended(g: AttemptGroupView): string | null {
  return g.review?.recommendation?.pick ?? null;
}

export type ChecksTone = "ok" | "bad" | "run" | "none";

export function checksTone(a: AttemptView): ChecksTone {
  if (!a.checks) return "none";
  if (a.checks.running) return "run";
  return a.checks.ok ? "ok" : "bad";
}

export type DiffLine = { text: string; kind: "add" | "del" | "hunk" | "file" | "ctx" };

/** Lines of a unified diff, marked for colour. */
export function diffLines(patch: string): DiffLine[] {
  return patch
    .replace(/\n$/, "")
    .split("\n")
    .map((text) => {
      if (text.startsWith("diff --git") || text.startsWith("+++") || text.startsWith("---") || text.startsWith("index ") || text.startsWith("new file")) return { text, kind: "file" as const };
      if (text.startsWith("@@")) return { text, kind: "hunk" as const };
      if (text.startsWith("+")) return { text, kind: "add" as const };
      if (text.startsWith("-")) return { text, kind: "del" as const };
      return { text, kind: "ctx" as const };
    });
}

/** The smallest change among attempts that changed something, a hint when nothing else tells them apart. */
export function smallest(g: AttemptGroupView): string | null {
  const changed = g.attempts.filter((a) => a.files.length > 0 && canKeep(a));
  if (changed.length < 2) return null;
  return [...changed].sort((a, b) => a.added + a.removed - (b.added + b.removed))[0]?.id ?? null;
}

/** The first line of a task worth showing: not a heading, not an empty list item. */
export function taskLine(task: string): string {
  return task.split("\n").map((l) => l.trim()).find((l) => l && !l.startsWith("#") && l !== "-") ?? task.trim();
}
