import type { Event, FileChange, RunEnd } from "@threadline/api-client";
import { parsePlan, type PlanItem } from "./timeline";
import { runEndOf } from "../../entities/feature";
import { shortPaths } from "../../entities/source";

export type ProgressStep = { tool: string; target: string; at: number; ms: number | null };
export type BuildRun = { id: string; agent: string; asked: string; started: number; ms: number | null; ok: boolean | null; end: RunEnd | null; plan: PlanItem[]; steps: ProgressStep[] };

/** The build runs of a feature, oldest first: what was asked, the plan, and each step with how long it took. */
export function buildRuns(events: Event[]): BuildRun[] {
  const runs = new Map<string, BuildRun>();
  let asked = "";
  for (const e of events) {
    const k = e.kind;
    if (k.type === "message_sent") asked = k.text;
    else if (k.type === "run_started" && (k.purpose ?? "build") === "build") runs.set(k.run_id, { id: k.run_id, agent: k.agent, asked, started: e.at_ms, ms: null, ok: null, end: null, plan: [], steps: [] });
    else if (k.type === "agent_tool") {
      const run = runs.get(k.run_id);
      if (!run) continue;
      if (k.tool === "TodoWrite") run.plan = parsePlan(k.target);
      else {
        const last = run.steps[run.steps.length - 1];
        if (last && last.ms === null) last.ms = e.at_ms - last.at;
        run.steps.push({ tool: k.tool, target: k.target, at: e.at_ms, ms: null });
      }
    } else if (k.type === "run_finished") {
      const run = runs.get(k.run_id);
      if (!run) continue;
      run.ms = k.duration_ms;
      run.ok = k.ok;
      run.end = runEndOf(k);
      const last = run.steps[run.steps.length - 1];
      if (last && last.ms === null) last.ms = Math.max(0, e.at_ms - last.at);
    }
  }
  return [...runs.values()];
}

export type FileGroup = { dir: string; files: (FileChange & { name: string })[]; added: number; removed: number };

/** Changed files by folder, folders in path order. */
export function fileTree(files: FileChange[]): FileGroup[] {
  const groups = new Map<string, FileGroup>();
  for (const f of files) {
    const at = f.path.lastIndexOf("/");
    const dir = at < 0 ? "" : f.path.slice(0, at);
    const g = groups.get(dir) ?? { dir, files: [], added: 0, removed: 0 };
    g.files.push({ ...f, name: f.path.slice(at + 1) });
    g.added += f.added;
    g.removed += f.removed;
    groups.set(dir, g);
  }
  return [...groups.values()].sort((a, b) => a.dir.localeCompare(b.dir));
}

const TEMP = /(?:\/private)?(?:\/var\/folders\/[^/\s]+\/[^/\s]+\/T|\/tmp)\/(?:[^/\s"'`]+\/)*(?=[^/\s"'`]+\/[^/\s"'`]+)/g;

/**
 * A step's target as a person would say it: no feature folder in front of every path, no `cd` into a folder first,
 * no variables set for the command, and a temporary folder cut down to its last two names.
 */
export function shortTarget(target: string, roots: (string | undefined)[]): string {
  return shortPaths(target.split("\n")[0] ?? "", roots)
    .replace(TEMP, "…/")
    .replace(/^cd\s+\S+\s*(&&|;)\s*/, "")
    .replace(/^(?:[A-Z_][A-Z0-9_]*=\S*\s+)+/, "")
    .replace(/\s+/g, " ");
}
