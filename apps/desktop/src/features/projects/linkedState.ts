import type { LinkedStatus } from "@threadline/api-client";
import type { Tone } from "@threadline/ui";

type StateKey = "working" | "done" | "noChanges" | "checksOk" | "checksBad" | "merged" | "folderGone" | "prMerged" | "prClosed" | "prFailing" | "prRunning" | "prOpen";

/** The badge of a linked repository: its pull request once it has one, else its folder. */
export function stateOf(s: LinkedStatus, running: boolean): { tone: Tone; key: StateKey } {
  const pr = s.link.shipped;
  if (pr?.url) {
    if (pr.merged) return { tone: "ok", key: "prMerged" };
    if (pr.closed) return { tone: "neutral", key: "prClosed" };
    if (pr.failing.length > 0) return { tone: "bad", key: "prFailing" };
    if (pr.pending) return { tone: "accent", key: "prRunning" };
  }
  if (s.error) return { tone: "bad", key: "folderGone" };
  if (running) return { tone: "accent", key: "working" };
  if (pr && !pr.url) return { tone: "ok", key: "merged" };
  if (pr?.url) return { tone: "accent", key: "prOpen" };
  if (s.link.checks && !s.link.checks.ok) return { tone: "bad", key: "checksBad" };
  if (s.link.checks?.ok) return { tone: "ok", key: "checksOk" };
  return s.files.length > 0 ? { tone: "ok", key: "done" } : { tone: "neutral", key: "noChanges" };
}
