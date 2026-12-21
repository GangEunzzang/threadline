import type { QueryClient } from "@tanstack/react-query";
import { onDaemonEvent, type DaemonEvent, type Event } from "@threadline/api-client";
import { keys } from "../shared/queryKeys";
import { applyTermAgent } from "../entities/term-agent";
import { notifyAutomation, notifyIfAway, notifyTermAgent } from "./notify";

const WRITES = /edit|write|patch|bash|command|exec|shell/i;
const QUIET = new Set(["agent_text", "agent_tool", "agent_usage", "agent_context", "task_step"]);
const FINISHES = new Set(["run_finished", "design_round_finished", "checks_finished", "shipped", "pr_merged", "pr_checks", "screen_run_finished"]);

export function applyDaemonEvent(client: QueryClient, msg: DaemonEvent) {
  if (msg.kind === "bots") void client.invalidateQueries({ queryKey: keys.bots });
  if (msg.kind === "host") {
    void client.invalidateQueries({ queryKey: keys.remoteHosts });
    return;
  }
  if (msg.kind === "plugins") void client.invalidateQueries({ queryKey: keys.plugins });
  if (msg.kind === "term_agent") {
    if (applyTermAgent(client, msg.pane, msg.status) && msg.status) notifyTermAgent(client, msg.status);
    return;
  }
  if (msg.kind === "capture") {
    void client.invalidateQueries({ queryKey: keys.outsideLive });
    void client.invalidateQueries({ queryKey: keys.threads(msg.repo) });
    void client.invalidateQueries({ queryKey: keys.collecting(msg.repo) });
    return;
  }
  if (msg.kind === "agent_browser") {
    void client.invalidateQueries({ queryKey: keys.agentBrowser(msg.repo, msg.id) });
    return;
  }
  if (msg.kind === "automations") {
    void client.invalidateQueries({ queryKey: keys.automations(msg.repo) });
    if (msg.notice) notifyAutomation(client, msg.repo, msg.notice);
    return;
  }
  if (msg.kind !== "thread") return;
  const { repo, event } = msg;
  const thread = keys.thread(repo, event.feature_id);
  client.setQueryData<Event[]>(thread, (prev) => (prev && !prev.some((e) => e.seq === event.seq) ? [...prev, event] : prev));
  // A load already in flight may have been read before this event; load again once it lands so the event isn't lost.
  const loading = client.getQueryCache().find<Event[]>({ queryKey: thread, exact: true });
  if (loading?.state.fetchStatus === "fetching") void loading.promise?.finally(() => void client.invalidateQueries({ queryKey: thread, exact: true }));
  if (event.kind.type === "agent_tool" || event.kind.type === "files_changed" || event.kind.type === "run_finished") {
    if (event.kind.type !== "agent_tool" || WRITES.test(event.kind.tool)) void client.invalidateQueries({ queryKey: keys.files(repo, event.feature_id) });
  }
  if (event.kind.type === "run_started" || event.kind.type === "run_finished" || event.kind.type === "docs_drafted") void client.invalidateQueries({ queryKey: keys.runs(repo) });
  if (event.kind.type === "agent_tool") void client.invalidateQueries({ queryKey: ["workers", repo] }, { cancelRefetch: false });
  if (event.kind.type === "agent_text" || event.kind.type === "agent_tool" || event.kind.type === "agent_usage") return;
  void client.invalidateQueries({ queryKey: keys.features(repo) });
  void client.invalidateQueries({ queryKey: keys.feature(repo, event.feature_id) });
  void client.invalidateQueries({ queryKey: ["workers", repo] });
  if (!QUIET.has(event.kind.type)) void client.invalidateQueries({ queryKey: ["attempts", repo] });
  if (event.kind.type.startsWith("design") || event.kind.type === "shipped") void client.invalidateQueries({ queryKey: keys.library(repo) });
  if (event.kind.type.startsWith("doc") || event.kind.type === "shipped") void client.invalidateQueries({ queryKey: keys.docs(repo) });
  if (event.kind.type === "shipped") void client.invalidateQueries({ queryKey: ["doc", repo] });
  if (event.kind.type === "screen_run_finished" || event.kind.type === "run_finished") {
    void client.invalidateQueries({ queryKey: keys.screenChecks(repo, event.feature_id) });
    void client.invalidateQueries({ queryKey: ["map", repo] });
  }
  if (event.kind.type === "run_finished" || event.kind.type === "run_paused") void client.invalidateQueries({ queryKey: keys.usage });
  if (FINISHES.has(event.kind.type)) void client.invalidateQueries({ queryKey: keys.workFinished(repo) });
  if (event.kind.type === "shipped" || event.kind.type === "released" || event.kind.type === "pr_merged") void client.invalidateQueries({ queryKey: keys.releases(repo) });
  if (event.kind.type === "run_finished" || event.kind.type === "checks_finished" || event.kind.type === "shipped") void client.invalidateQueries({ queryKey: keys.automations(repo) });
  if (event.kind.type.startsWith("pr_")) void client.invalidateQueries({ queryKey: ["pr-status", repo, event.feature_id] });
  if (event.kind.type.startsWith("repo_") || event.kind.type.startsWith("linked_") || event.kind.type === "run_finished" || event.kind.type === "shipped") {
    void client.invalidateQueries({ queryKey: keys.linked(repo, event.feature_id) });
  }
  if (event.kind.type.startsWith("pr_") || ["shipped", "stacked_on", "restacked"].includes(event.kind.type)) void client.invalidateQueries({ queryKey: ["stack", repo] });
  if (event.kind.type === "branch_updated" || event.kind.type === "run_finished") void client.invalidateQueries({ queryKey: ["branch-status", repo, event.feature_id] });
  notifyIfAway(client, repo, event);
}

export function startSync(client: QueryClient) {
  return onDaemonEvent((msg) => applyDaemonEvent(client, msg));
}
