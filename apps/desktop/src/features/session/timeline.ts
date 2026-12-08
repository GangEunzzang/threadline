import type { Event, FileChange } from "@threadline/api-client";

export type PlanItem = { state: "done" | "doing" | "todo"; text: string };
export type Block = { type: "text"; text: string } | { type: "steps"; steps: { tool: string; target: string }[] } | { type: "plan"; items: PlanItem[] };

export function parsePlan(target: string): PlanItem[] {
  return target
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => ({ state: l.startsWith("[x]") ? "done" : l.startsWith("[~]") ? "doing" : "todo", text: l.replace(/^\[[ x~]\]\s*/, "") }) as PlanItem);
}

export type AgentItem = {
  kind: "agent";
  key: string;
  agent: string;
  branch: string;
  blocks: Block[];
  files: FileChange[];
  finished: null | { ok: boolean; summary: string | null; durationMs: number; costUsd: number | null };
};

export type Item =
  | { kind: "user"; key: string; text: string; at: number }
  | { kind: "system"; key: string; text: string; tone: "ok" | "bad" | "neutral" }
  | AgentItem;

export function buildTimeline(events: Event[]): Item[] {
  const items: Item[] = [];
  const runs = new Map<string, AgentItem>();
  const imported = new Set<number>();
  for (const e of events) {
    const k = e.kind;
    switch (k.type) {
      case "feature_created":
        items.push({ kind: "system", key: `s${e.seq}`, text: "Feature created. Edit the spec on the right, then approve it.", tone: "neutral" });
        break;
      case "spec_approved":
        items.push({ kind: "system", key: `s${e.seq}`, text: "Spec approved. Draft designs on the Design tab, or tell the agent what to build.", tone: "ok" });
        break;
      case "message_sent":
        items.push({ kind: "user", key: `u${e.seq}`, text: k.text, at: e.at_ms });
        break;
      case "run_started": {
        const item: AgentItem = { kind: "agent", key: `r${e.seq}`, agent: k.agent, branch: k.branch, blocks: [], files: [], finished: null };
        runs.set(k.run_id, item);
        items.push(item);
        break;
      }
      case "agent_text": {
        runs.get(k.run_id)?.blocks.push({ type: "text", text: k.text });
        break;
      }
      case "agent_tool": {
        const run = runs.get(k.run_id);
        if (!run) break;
        if (k.tool === "TodoWrite") {
          const plan = run.blocks.find((b) => b.type === "plan");
          if (plan && plan.type === "plan") plan.items = parsePlan(k.target);
          else run.blocks.push({ type: "plan", items: parsePlan(k.target) });
          break;
        }
        const last = run.blocks[run.blocks.length - 1];
        if (last?.type === "steps") last.steps.push({ tool: k.tool, target: k.target });
        else run.blocks.push({ type: "steps", steps: [{ tool: k.tool, target: k.target }] });
        break;
      }
      case "files_changed": {
        const run = runs.get(k.run_id);
        if (run) run.files = k.files;
        break;
      }
      case "run_finished": {
        const run = runs.get(k.run_id);
        if (run) run.finished = { ok: k.ok, summary: k.summary, durationMs: k.duration_ms, costUsd: k.cost_usd };
        break;
      }
      case "checks_finished":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: `${k.ok ? "Checks passed" : "Checks failed"} · ${k.command}`,
          tone: k.ok ? "ok" : "bad",
        });
        break;
      case "qa_verified":
        items.push({ kind: "system", key: `s${e.seq}`, text: "You marked the changes as verified.", tone: "ok" });
        break;
      case "shipped":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.method === "merge" ? `Merged into ${k.target} as ${k.commit.slice(0, 7)}.` : `Pull request opened against ${k.target}.`,
          tone: "ok",
        });
        break;
      case "design_requested":
        if (k.brief.startsWith("Imported ")) {
          imported.add(k.round);
          items.push({ kind: "system", key: `s${e.seq}`, text: "You added an image as a design option.", tone: "neutral" });
        } else items.push({ kind: "system", key: `s${e.seq}`, text: `Drafting designs · round ${k.round}`, tone: "neutral" });
        break;
      case "design_round_finished":
        if (imported.has(k.round)) break;
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.variants.length > 0 ? `${k.variants.length} design${k.variants.length === 1 ? "" : "s"} ready. Open the Design tab to pick one.` : "No designs came back this round.",
          tone: k.variants.length > 0 ? "ok" : "bad",
        });
        break;
      case "design_approved":
        items.push({ kind: "system", key: `s${e.seq}`, text: `Design ${k.key} approved. Tell the agent to build it.`, tone: "ok" });
        break;
      case "design_skipped":
        items.push({ kind: "system", key: `s${e.seq}`, text: "Design skipped.", tone: "neutral" });
        break;
      case "spec_questions":
        items.push({
          kind: "system",
          key: `s${e.seq}`,
          text: k.questions.length > 0 ? `The agent asked ${k.questions.length} question${k.questions.length === 1 ? "" : "s"} about the spec.` : "The agent found no gaps in the spec.",
          tone: k.questions.length > 0 ? "neutral" : "ok",
        });
        break;
      case "criteria_report": {
        const met = k.items.filter((i) => i.status === "done").length;
        items.push({ kind: "system", key: `s${e.seq}`, text: `${met} of ${k.items.length} done-when items met`, tone: met === k.items.length ? "ok" : "neutral" });
        break;
      }
      case "spec_answered":
      case "agent_session":
      case "spec_edited":
      case "checks_started":
        break;
    }
  }
  return items;
}

export function agentLabel(id: string): string {
  return id === "codex" ? "Codex" : "Claude Code";
}
