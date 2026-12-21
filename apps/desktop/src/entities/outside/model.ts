import type { LiveSession, WorkThread } from "@threadline/api-client";

export type ThreadFilter = "all" | "needs" | "running" | "review" | "done";

const DAY = 86_400_000;
/** Work that landed stays with work in progress this long, so the last week reads as one list. */
const RECENT_MS = 7 * DAY;

/** Landed, or sessions alone with nothing left to do. */
export function isSettled(t: WorkThread): boolean {
  return t.state === "merged" || t.state === "quiet";
}

export function threadMatches(t: WorkThread, filter: ThreadFilter, now = Date.now()): boolean {
  switch (filter) {
    case "all":
      return !isSettled(t) || now - t.updated_ms <= RECENT_MS;
    case "needs":
      return t.state === "waiting";
    case "running":
      return t.state === "working";
    case "review":
      return t.state === "in_review";
    case "done":
      return isSettled(t);
  }
}

/** Threads that became Threadline features show as those features. */
export function collected(list: WorkThread[] | undefined): WorkThread[] {
  return (list ?? []).filter((t) => !t.adopted);
}

/** Text typed into the find field: an issue key, `#12`, a branch, or words of the title. */
export function threadHas(t: WorkThread, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const number = q.startsWith("#") ? q.slice(1) : q;
  return (
    t.title.toLowerCase().includes(q) ||
    (t.issue_key?.toLowerCase().includes(q) ?? false) ||
    t.branches.some((b) => b.toLowerCase().includes(q)) ||
    (/^\d+$/.test(number) && t.prs.some((p) => String(p.number) === number))
  );
}

/** The short name a thread goes by in a list: its issue key, else the pull request, else nothing (the branch shows elsewhere). */
export function threadTag(t: WorkThread): string {
  if (t.issue_key) return t.issue_key;
  const pr = t.prs[t.prs.length - 1];
  return t.kind === "pull_request" && pr ? `#${pr.number}` : "";
}

export type ThreadCounts = { sessions: number; commits: number; prs: number; merged: number; open: number };

export function threadCounts(t: WorkThread): ThreadCounts {
  return {
    sessions: t.sessions.length,
    commits: t.commits,
    prs: t.prs.length,
    merged: t.prs.filter((p) => p.state === "merged").length,
    open: t.prs.filter((p) => p.state === "open" || p.state === "draft").length,
  };
}

/** The session that says what the thread is doing now: one waiting on the person first, then one at work. */
export function liveOf(t: WorkThread) {
  const live = t.sessions.filter((s) => s.live);
  return live.find((s) => s.state === "waiting") ?? live[0] ?? null;
}

export type OutsideRollUp = { working: number; waiting: number };

export function outsideRollUp(list: LiveSession[] | undefined): OutsideRollUp {
  const out = { working: 0, waiting: 0 };
  for (const s of list ?? []) {
    if (s.state === "waiting") out.waiting += 1;
    else if (s.state === "working") out.working += 1;
  }
  return out;
}
