import type { AgentHooks, TermAgentState, TermAgentStatus } from "@threadline/api-client";

/** Most urgent first: what a roll-up or a feature shows when several agents disagree. */
const URGENCY: Record<TermAgentState, number> = { waiting: 0, error: 1, working: 2, done: 3 };

export function replace(list: TermAgentStatus[] | undefined, pane: string, status: TermAgentStatus | null): TermAgentStatus[] {
  const rest = (list ?? []).filter((s) => s.pane !== pane);
  return status ? [status, ...rest] : rest;
}

/** It just finished, failed, or started waiting on you. */
export function callsYou(before: TermAgentStatus | undefined, after: TermAgentStatus | null): boolean {
  if (!after || after.state === "working") return false;
  return before?.state !== after.state || (after.state === "waiting" && before?.detail !== after.detail);
}

export function mostUrgent(list: TermAgentStatus[]): TermAgentStatus | null {
  return [...list].sort((a, b) => URGENCY[a.state] - URGENCY[b.state] || b.at_ms - a.at_ms)[0] ?? null;
}

export function ofFeature(list: TermAgentStatus[] | undefined, repo: string, feature: string): TermAgentStatus[] {
  return (list ?? []).filter((s) => s.repo === repo && s.feature === feature);
}

export type RollUp = Record<TermAgentState, number>;

export function rollUp(list: TermAgentStatus[] | undefined): RollUp {
  const out: RollUp = { working: 0, waiting: 0, done: 0, error: 0 };
  for (const s of list ?? []) out[s.state] += 1;
  return out;
}

/** Agents found on this Mac whose hooks aren't in yet, or miss one added since; empty when there's nothing to offer. */
export function missingHooks(v: AgentHooks | undefined): string[] {
  if (!v?.ready) return [];
  return v.agents.filter((a) => a.found && (!a.installed || a.outdated) && !a.error).map((a) => a.name);
}

/** Agents that have Threadline's hooks but won't run them until they're told to trust them. */
export function untrustedHooks(v: AgentHooks | undefined): string[] {
  return (v?.agents ?? []).filter((a) => a.untrusted && !a.error).map((a) => a.name);
}
