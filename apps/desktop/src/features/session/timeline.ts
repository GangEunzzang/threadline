import type { Event, FileChange } from "@threadline/api-client";

export type Block = { type: "text"; text: string } | { type: "steps"; steps: { tool: string; target: string }[] };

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
  | { kind: "system"; key: string; text: string; tone: "ok" | "neutral" }
  | AgentItem;

export function buildTimeline(events: Event[]): Item[] {
  const items: Item[] = [];
  const runs = new Map<string, AgentItem>();
  for (const e of events) {
    const k = e.kind;
    switch (k.type) {
      case "feature_created":
        items.push({ kind: "system", key: `s${e.seq}`, text: "Feature created. Edit the spec on the right, then approve it.", tone: "neutral" });
        break;
      case "spec_approved":
        items.push({ kind: "system", key: `s${e.seq}`, text: "Spec approved. Tell the agent what to build first.", tone: "ok" });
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
      case "agent_session":
      case "spec_edited":
        break;
    }
  }
  return items;
}

export function agentLabel(id: string): string {
  return id === "codex" ? "Codex" : "Claude Code";
}
