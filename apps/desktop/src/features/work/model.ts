import type { FeatureView, Finished, RepoInfo, TermAgentStatus, WorkThread } from "@threadline/api-client";
import { create } from "zustand";
import { tr, type Dict } from "../../shared/i18n";
import { needOf, type Need } from "../../entities/feature";
import { isSettled, threadMatches } from "../../entities/outside/model";
import { mostUrgent, ofFeature } from "../../entities/term-agent/model";
import { agentName } from "../../shared/agentName";

export type Filter = "all" | "needs" | "running" | "review" | "done";
export type Who = "running" | "queued" | "you" | "idle" | "done";

/** `term`: the most pressing agent CLI in one of the feature's terminals, when its hooks report. `crew`: a lead's workers while any of them runs. */
export type WorkRow = { repo: RepoInfo; f: FeatureView; need: Need | null; who: Who; term: TermAgentStatus | null; crew?: Crew | null };
export type Crew = { total: number; working: number };

/** A lead's workers in the same list, when at least one of them is running. */
export function crewOf(f: FeatureView, features: FeatureView[]): Crew | null {
  if (f.parent) return null;
  const mine = features.filter((w) => w.parent === f.id);
  const working = mine.filter(isRunning).length;
  return working > 0 ? { total: mine.length, working } : null;
}

export const isRunning = (f: FeatureView) => !!(f.last_run?.running || f.checks?.running);
export const isDone = (f: FeatureView) => f.group === "shipped";
export const openPr = (f: FeatureView) => f.shipped?.method === "pull_request" && f.shipped.merged_ms == null && !f.shipped.closed && !f.shipped.stale;

export function whoOf(f: FeatureView, need: Need | null): Who {
  if (isDone(f)) return "done";
  if (isRunning(f)) return "running";
  if (f.waiting_for) return "queued";
  if (need) return "you";
  return "idle";
}

const copy: Dict<"screenFailed" | "seeChecks" | "termWaiting" | "openTerminal"> = {
  en: { screenFailed: "Screen check failed · {screen}", seeChecks: "See checks", termWaiting: "{agent} is waiting for you in the terminal", openTerminal: "Open the terminal" },
  ko: { screenFailed: "화면 점검 실패 · {screen}", seeChecks: "점검 보기", termWaiting: "{agent}가 터미널에서 나를 기다려요", openTerminal: "터미널 열기" },
};

/** A terminal agent waiting on you is what the feature needs right now; one at work counts as running. */
function withTerminal(row: Omit<WorkRow, "term">, term: TermAgentStatus | null): WorkRow {
  if (!term || isDone(row.f)) return { ...row, term: null };
  if (term.state === "waiting") {
    const t = tr(copy);
    return { ...row, term, need: { kind: "decide", text: term.detail ?? t("termWaiting", { agent: agentName(term.agent) }), action: t("openTerminal"), tab: "changes" }, who: "you" };
  }
  if (term.state === "working" && row.who !== "running") return { ...row, term, who: "running" };
  return { ...row, term };
}

export function rowsOf(repo: RepoInfo, features: FeatureView[], terminals?: TermAgentStatus[]): WorkRow[] {
  const t = tr(copy);
  return features.map((f) => {
    const next = isDone(f) ? null : needOf(f);
    const failed = !isDone(f) && !isRunning(f) && f.screen_checks?.find((screen) => !screen.stale && !screen.passed);
    const need: Need | null = failed && (!next || next.tab === "ship" && next.kind === "ready")
      ? { kind: "failed", text: t("screenFailed", { screen: failed.name }), action: t("seeChecks"), tab: "checks" }
      : next;
    const crew = crewOf(f, features);
    const row = withTerminal({ repo, f, need, who: whoOf(f, need) }, mostUrgent(ofFeature(terminals, repo.path, f.id)));
    return crew ? { ...row, crew, who: row.who === "idle" || row.who === "queued" ? "running" : row.who } : row;
  });
}

/** `all` is every feature, shipped ones too, so no other filter can ever hold more than it does. */
export function matches(row: WorkRow, filter: Filter): boolean {
  const done = isDone(row.f);
  switch (filter) {
    case "all":
      return true;
    case "needs":
      return row.need !== null;
    case "running":
      return row.who === "running" || row.who === "queued";
    case "review":
      return !done && openPr(row.f);
    case "done":
      return done;
  }
}

export const FILTERS: Filter[] = ["all", "needs", "running", "review", "done"];

/** The number on each filter of All work: features and collected threads through the same two predicates the list uses. */
export function filterCounts(rows: WorkRow[], threads: WorkThread[]): Record<Filter, number> {
  const count = (f: Filter) => rows.filter((r) => matches(r, f)).length + threads.filter((t) => threadMatches(t, f)).length;
  return { all: count("all"), needs: count("needs"), running: count("running"), review: count("review"), done: count("done") };
}

/** Work that hasn't landed: what the headline calls in progress. */
export function inProgress(rows: WorkRow[], threads: WorkThread[]): number {
  return rows.filter((r) => !isDone(r.f)).length + threads.filter((t) => !isSettled(t)).length;
}

const URGENCY: Record<Who, number> = { you: 0, running: 1, queued: 2, idle: 3, done: 4 };

/** Waiting on you first, then running, then the rest; newest activity first inside each. */
export function sortRows(rows: WorkRow[]): WorkRow[] {
  return [...rows].sort((a, b) => URGENCY[a.who] - URGENCY[b.who] || b.f.updated_ms - a.f.updated_ms);
}

/** `#123` for a pull request, else the branch the agent works on. */
export function branchOf(f: FeatureView): { pr: string | null; branch: string | null } {
  const pr = f.shipped?.url?.match(/\/pull\/(\d+)/)?.[1] ?? f.shipped?.url?.match(/\/merge_requests\/(\d+)/)?.[1];
  if (f.shipped?.url) return { pr: pr ? `#${pr}` : f.shipped.url, branch: null };
  return { pr: null, branch: f.last_run?.branch ?? null };
}

export type DoneItem = { repo: RepoInfo; item: Finished };

const KEY = "threadline.done";
type Saved = { since: number; marks: Record<string, boolean>; archived: string[] };

function load(): Saved {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { since: 0, marks: {}, archived: [], ...(JSON.parse(raw) as Partial<Saved>) };
  } catch {
    return { since: Date.now(), marks: {}, archived: [] };
  }
  const first = { since: Date.now(), marks: {}, archived: [] };
  save(first);
  return first;
}

function save(s: Saved) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    return;
  }
}

export const doneKey = (repo: string, item: Finished) => `${repo}|${item.key}`;

/** Unread when it ended after the last "Mark all reviewed" and wasn't reviewed since, or was marked unread by hand. */
export function isUnreadDone(s: Pick<Saved, "since" | "marks">, key: string, at_ms: number): boolean {
  const mark = s.marks[key];
  return mark === undefined ? at_ms > s.since : !mark;
}

type DoneStore = Saved & {
  review: (keys: string[]) => void;
  unread: (key: string) => void;
  archive: (keys: string[]) => void;
  restore: (keys: string[]) => void;
  reviewAll: (now?: number) => void;
};

export const useDoneInbox = create<DoneStore>((set, get) => {
  const put = (next: Saved) => {
    save(next);
    set(next);
  };
  const saved = () => ({ since: get().since, marks: get().marks, archived: get().archived });
  return {
    ...load(),
    review: (keys) => put({ ...saved(), marks: { ...get().marks, ...Object.fromEntries(keys.map((k) => [k, true])) } }),
    unread: (key) => put({ ...saved(), marks: { ...get().marks, [key]: false } }),
    archive: (keys) => put({ ...saved(), archived: [...new Set([...get().archived, ...keys])].slice(-2000) }),
    restore: (keys) => put({ ...saved(), archived: get().archived.filter((k) => !keys.includes(k)) }),
    reviewAll: (now = Date.now()) => put({ since: now, marks: {}, archived: get().archived }),
  };
});

export function sortDone(items: DoneItem[]): DoneItem[] {
  return [...items].sort((a, b) => b.item.at_ms - a.item.at_ms);
}
