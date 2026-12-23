import type { IssueSource } from "@threadline/api-client";

/** The tracker the issue list opens on: one the person connected themselves (Linear, Jira) before GitHub, which is there whenever the repository is. */
export function defaultTracker(connected: readonly { source: IssueSource }[]): IssueSource | null {
  return (connected.find((c) => c.source !== "github") ?? connected[0])?.source ?? null;
}
