import type { Event, FeatureView, FileChange, Question, RunEnd, Say, StageId } from "@threadline/api-client";

export type Tone = "working" | "you" | "bad" | "ok" | "idle";

export type Need =
  | { kind: "questions"; questions: { id: string; question: string; options: string[] }[] }
  | { kind: "approve" }
  | { kind: "asked"; text: string }
  | { kind: "permission"; text: string }
  | { kind: "limit"; resets: number | null }
  | { kind: "failed"; stage: StageId }
  | { kind: "decide"; stage: StageId; say: Say }
  | { kind: "ready" };

/** Why a run ended. An event from before the reason was recorded says only that it did not finish, never that it failed. */
export function runEndOf(run: { ok: boolean; end?: RunEnd | null }): RunEnd {
  return run.end ?? (run.ok ? "finished" : "unknown");
}

function stage(f: FeatureView, id: StageId) {
  return f.stages.find((s) => s.id === id);
}

/** The same order the Mac's inbox uses: spec first, then what the agent asked, then failures. */
export function needOf(f: FeatureView): Need | null {
  const open = f.questions.filter((q) => q.answer === null);
  if (!f.spec_approved && open.length > 0) return { kind: "questions", questions: open };
  if (stage(f, "spec")?.status === "needs_you") return { kind: "approve" };
  if (f.asked) return f.asked.kind === "question" ? { kind: "asked", text: f.asked.text } : { kind: "permission", text: f.asked.text };
  const build = stage(f, "build");
  if (f.paused && (build?.say.code === "limit_hit" || build?.status === "failed")) return { kind: "limit", resets: f.paused.resets_ms };
  for (const id of ["design", "build", "qa", "ship"] as StageId[]) {
    const s = stage(f, id);
    if (s?.status === "failed") return { kind: "failed", stage: id };
    if (s?.status === "needs_you") return id === "ship" ? { kind: "ready" } : { kind: "decide", stage: id, say: s.say };
  }
  return null;
}

export function toneOf(f: FeatureView): Tone {
  if (f.last_run?.running) return "working";
  const need = needOf(f);
  if (need && need.kind === "failed") return "bad";
  if (need) return "you";
  if (f.group === "shipped") return "ok";
  return "idle";
}

export type Row =
  | { kind: "you"; key: string; text: string; queued?: boolean }
  | { kind: "agent"; key: string; agent: string; text: string; files: FileChange[]; steps: number; last: string | null }
  | { kind: "refused"; key: string; tool: string; target: string; rule: string; allowed: "once" | "always" | null }
  | { kind: "questions"; key: string; questions: Question[] }
  | { kind: "end"; key: string; ok: boolean; end: RunEnd; ms: number; cost: number | null }
  | { kind: "note"; key: string; note: NoteKind; vars: Record<string, string | number>; screen?: string };

export type NoteKind = "specApproved" | "checksPassed" | "checksFailed" | "screenPassed" | "screenFailed" | "merged" | "prOpened" | "prMerged" | "prClosed" | "cleared" | "limit";

/** The chat as the phone shows it: your messages, the agent's replies with the files they touched, and the moments that need you. */
export function chatRows(events: Event[]): Row[] {
  const rows: Row[] = [];
  const agents = new Map<string, string>();
  let reply: Extract<Row, { kind: "agent" }> | null = null;
  const replyFor = (run: string, seq: number) => {
    if (!reply || reply.key.split(":")[0] !== run) {
      reply = { kind: "agent", key: `${run}:${seq}`, agent: agents.get(run) ?? "", text: "", files: [], steps: 0, last: null };
      rows.push(reply);
    }
    return reply;
  };
  for (const e of events) {
    const k = e.kind;
    const key = String(e.seq);
    switch (k.type) {
      case "feature_created":
        if (k.description.trim()) rows.push({ kind: "you", key, text: k.description });
        break;
      case "message_sent":
        reply = null;
        rows.push({ kind: "you", key, text: k.text });
        break;
      case "run_started":
        agents.set(k.run_id, k.agent);
        reply = null;
        break;
      case "agent_text": {
        const r = replyFor(k.run_id, e.seq);
        r.text = r.text ? `${r.text}\n\n${k.text}` : k.text;
        break;
      }
      case "agent_tool": {
        const r = replyFor(k.run_id, e.seq);
        r.steps += 1;
        r.last = k.target ? `${k.tool} ${k.target}` : k.tool;
        break;
      }
      case "files_changed":
        replyFor(k.run_id, e.seq).files = k.files;
        break;
      case "tool_refused":
        if (!rows.some((r) => r.kind === "refused" && r.rule === k.rule && !r.allowed)) rows.push({ kind: "refused", key, tool: k.tool, target: k.target, rule: k.rule, allowed: null });
        break;
      case "tool_allowed":
        for (const r of rows) if (r.kind === "refused" && r.rule === k.rule && !r.allowed) r.allowed = k.always ? "always" : "once";
        break;
      case "spec_questions":
        if (k.questions.length > 0) rows.push({ kind: "questions", key, questions: k.questions });
        break;
      case "run_finished":
        rows.push({ kind: "end", key, ok: k.ok, end: runEndOf(k), ms: k.duration_ms, cost: k.cost_usd });
        reply = null;
        break;
      case "run_paused":
        rows.push({ kind: "note", key, note: "limit", vars: {} });
        break;
      case "spec_approved":
        rows.push({ kind: "note", key, note: "specApproved", vars: {} });
        break;
      case "checks_finished":
        rows.push({ kind: "note", key, note: k.ok ? "checksPassed" : "checksFailed", vars: { command: k.command } });
        break;
      case "screen_run_finished":
        rows.push({ kind: "note", key, note: k.passed ? "screenPassed" : "screenFailed", vars: { name: k.name, passed: k.steps_passed, total: k.steps }, screen: k.screen });
        break;
      case "shipped":
        rows.push({ kind: "note", key, note: k.method === "merge" ? "merged" : "prOpened", vars: { target: k.target } });
        break;
      case "pr_merged":
        rows.push({ kind: "note", key, note: "prMerged", vars: {} });
        break;
      case "pr_closed":
        rows.push({ kind: "note", key, note: "prClosed", vars: {} });
        break;
      case "session_cleared":
        rows.length = 0;
        rows.push({ kind: "note", key, note: "cleared", vars: {} });
        reply = null;
        break;
      default:
        break;
    }
  }
  return rows.filter((r) => r.kind !== "agent" || r.text || r.files.length > 0 || r.steps > 0);
}

export function agentLabel(id: string): string {
  return id === "claude_code" ? "Claude Code" : id === "codex" ? "Codex" : id;
}
