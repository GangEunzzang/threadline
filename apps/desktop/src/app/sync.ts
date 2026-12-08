import type { QueryClient } from "@tanstack/react-query";
import { onDaemonEvent, type DaemonEvent, type Event } from "@threadline/api-client";
import { keys } from "../shared/queryKeys";


export function applyDaemonEvent(client: QueryClient, msg: DaemonEvent) {
  if (msg.kind !== "thread") return;
  const { repo, event } = msg;
  client.setQueryData<Event[]>(keys.thread(repo, event.feature_id), (prev) =>
    prev && !prev.some((e) => e.seq === event.seq) ? [...prev, event] : prev,
  );
  if (event.kind.type === "agent_text" || event.kind.type === "agent_tool") return;
  void client.invalidateQueries({ queryKey: keys.features(repo) });
  void client.invalidateQueries({ queryKey: keys.feature(repo, event.feature_id) });
}

export function startSync(client: QueryClient) {
  return onDaemonEvent((msg) => applyDaemonEvent(client, msg));
}
