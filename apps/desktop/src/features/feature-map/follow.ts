import type { MapView, QueueView, RunBatch } from "@threadline/api-client";

/** What the run panel should show now: the screen Run all is on, else the newest run going. `key` changes when a new batch or run starts. */
export type FollowTarget = { screen: string; key: string };

export function followTarget(v: MapView | undefined): FollowTarget | null {
  if (!v) return null;
  const batch = v.queue.batch;
  const current = v.queue.current;
  if (batch && batch.finished_ms === null) {
    const next = current && !current.feature ? current : v.queue.waiting.find((r) => r.batch);
    const screen = next?.screen ?? [...batch.items].reverse().find((i) => i.outcome)?.screen;
    if (screen) return { screen, key: batch.id };
  }
  const going = v.screens.filter((s) => s.running).sort((a, b) => Number(b.running?.started_ms ?? 0) - Number(a.running?.started_ms ?? 0))[0];
  if (going?.running) return { screen: going.id, key: going.running.run };
  if (current && !current.feature) return { screen: current.screen, key: `queued-${current.screen}` };
  return null;
}

/** Whether the panel opens or moves on its own, given what it shows and what is running. */
export function nextScreen(target: FollowTarget | null, viewing: string | null, follow: boolean, closedFor: string | null, seen: boolean): string | null {
  if (!target) return null;
  if (viewing === null) return !seen && closedFor !== target.key ? target.screen : null;
  return follow && viewing !== target.screen ? target.screen : null;
}

export function batchRunning(b: RunBatch | null | undefined): b is RunBatch {
  return !!b && b.finished_ms === null;
}

/** The queue without Run all's own entries, which the header shows as progress instead. */
export function withoutBatch(q: QueueView): QueueView {
  return { ...q, current: q.current?.batch ? null : q.current, waiting: q.waiting.filter((r) => !r.batch) };
}
