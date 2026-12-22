import type { Query, QueryClient, QueryKey } from "@tanstack/react-query";
import { onDaemonEvent, type DaemonEvent, type Event } from "@threadline/api-client";
import { keys } from "../shared/queryKeys";
import { applyTermAgent } from "../entities/term-agent";
import { notifyAutomation, notifyChecks, notifyIfAway, notifyReport, notifyTermAgent } from "./notify";

const WRITES = /edit|write|patch|bash|command|exec|shell/i;
const QUIET = new Set(["agent_text", "agent_tool", "agent_usage", "agent_context", "task_step"]);
const FINISHES = new Set(["run_finished", "design_round_finished", "checks_finished", "shipped", "pr_merged", "pr_checks", "screen_run_finished"]);

const again = new WeakSet<Query>();

/** Marks the answers under a key (every answer without one) out of date. A first load already in flight may have been read before the change, and an invalidation doesn't restart it, so it is loaded once more when it lands. */
export function reread(client: QueryClient, queryKey?: QueryKey, options?: { cancelRefetch: boolean }) {
  for (const q of client.getQueryCache().findAll({ queryKey })) {
    if (q.state.fetchStatus !== "fetching" || q.state.data !== undefined || again.has(q)) continue;
    again.add(q);
    const landed = () => {
      again.delete(q);
      void client.invalidateQueries({ queryKey: q.queryKey, exact: true });
    };
    void q.promise?.then(landed, landed);
  }
  void client.invalidateQueries({ queryKey }, options);
}

export function applyDaemonEvent(client: QueryClient, msg: DaemonEvent) {
  if (msg.kind === "bots") reread(client, keys.bots);
  if (msg.kind === "host") {
    reread(client, keys.remoteHosts);
    return;
  }
  if (msg.kind === "plugins") reread(client, keys.plugins);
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
  if (msg.kind === "device") {
    reread(client, keys.device(msg.repo, msg.id));
    return;
  }
  if (msg.kind === "term_layout") {
    reread(client, keys.termLayout(msg.repo, msg.id));
    return;
  }
  if (msg.kind === "ci") {
    void client.invalidateQueries({ queryKey: keys.ci(msg.repo) });
    if (msg.notice) notifyChecks(client, msg.repo, msg.notice);
    return;
  }
  if (msg.kind === "report") {
    void client.invalidateQueries({ queryKey: ["report-settings", msg.repo] });
    notifyReport(client, msg.repo, msg.from_ms, msg.to_ms);
    return;
  }
  if (msg.kind === "agent_browser") {
    reread(client, keys.agentBrowser(msg.repo, msg.id));
    reread(client, keys.appNotes(msg.repo, msg.id));
    reread(client, keys.browserPins(msg.repo, msg.id));
    return;
  }
  if (msg.kind === "automations") {
    reread(client, keys.automations(msg.repo));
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
    if (event.kind.type !== "agent_tool" || WRITES.test(event.kind.tool)) reread(client, keys.files(repo, event.feature_id));
  }
  if (event.kind.type === "run_started" || event.kind.type === "run_finished" || event.kind.type === "docs_drafted") reread(client, keys.runs(repo));
  if (event.kind.type === "agent_tool") reread(client, ["workers", repo], { cancelRefetch: false });
  if (event.kind.type === "agent_text" || event.kind.type === "agent_tool" || event.kind.type === "agent_usage") return;
  reread(client, keys.features(repo));
  reread(client, keys.feature(repo, event.feature_id));
  reread(client, ["workers", repo]);
  if (!QUIET.has(event.kind.type)) reread(client, ["attempts", repo]);
  if (event.kind.type.startsWith("design") || event.kind.type === "shipped") reread(client, keys.library(repo));
  if (event.kind.type.startsWith("doc") || event.kind.type === "shipped") reread(client, keys.docs(repo));
  if (event.kind.type === "shipped") reread(client, ["doc", repo]);
  if (event.kind.type === "screen_run_finished" || event.kind.type === "run_finished") {
    reread(client, keys.screenChecks(repo, event.feature_id));
    reread(client, ["map", repo]);
  }
  if (event.kind.type === "run_finished" || event.kind.type === "run_paused") reread(client, keys.usage);
  if (FINISHES.has(event.kind.type)) reread(client, keys.workFinished(repo));
  if (event.kind.type === "shipped" || event.kind.type === "released" || event.kind.type === "pr_merged") reread(client, keys.releases(repo));
  if (event.kind.type === "run_finished" || event.kind.type === "checks_finished" || event.kind.type === "shipped") reread(client, keys.automations(repo));
  if (event.kind.type.startsWith("pr_")) reread(client, ["pr-status", repo, event.feature_id]);
  if (event.kind.type.startsWith("repo_") || event.kind.type.startsWith("linked_") || event.kind.type === "run_finished" || event.kind.type === "shipped") {
    reread(client, keys.linked(repo, event.feature_id));
  }
  if (event.kind.type.startsWith("pr_") || ["shipped", "stacked_on", "restacked"].includes(event.kind.type)) reread(client, ["stack", repo]);
  if (event.kind.type === "branch_updated" || event.kind.type === "run_finished") reread(client, ["branch-status", repo, event.feature_id]);
  notifyIfAway(client, repo, event);
}

export function startSync(client: QueryClient) {
  return onDaemonEvent((msg) => applyDaemonEvent(client, msg));
}
