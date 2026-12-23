// Features as rows of work, and the one set of predicates every count of them goes through.
import type { FeatureView, RepoInfo, TermAgentStatus, WorkThread } from "@threadline/api-client";
import { tr, type Dict } from "../../shared/i18n";
import { needOf, type Need } from "./needs";
import { isSettled, threadMatches } from "../outside/model";
import { mostUrgent, ofFeature } from "../term-agent/model";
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
  ko: { screenFailed: "화면 점검 실패 · {screen}", seeChecks: "점검 보기", termWaiting: "{agent}이(가) 터미널에서 나를 기다려요", openTerminal: "터미널 열기" },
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

/**
 * The one answer to "does this wait on me": a feature that isn't shipped and has a next step only the person can take,
 * a failed run included. The sidebar, the Dock badge, the menu bar, the Brief, All work and Features all count through it.
 */
export const waitsOnYou = (row: WorkRow): boolean => !isDone(row.f) && row.need !== null;

/** Among those that wait on you: the run, the checks or CI failed, or the agent is paused. */
export const isBlocked = (row: WorkRow): boolean => waitsOnYou(row) && (row.need?.kind === "failed" || (!!row.f.paused && !row.f.last_run?.running));

/** `all` is every feature, shipped ones too, so no other filter can ever hold more than it does. */
export function matches(row: WorkRow, filter: Filter): boolean {
  const done = isDone(row.f);
  switch (filter) {
    case "all":
      return true;
    case "needs":
      return waitsOnYou(row);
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

export type WorkCounts = Record<Filter, number> & { blocked: number; open: number };

/** Every number about work in flight, from one place: `needs` waits on you (`blocked` of them failed), `open` hasn't landed. */
export function workCounts(rows: WorkRow[], threads: WorkThread[] = []): WorkCounts {
  return { ...filterCounts(rows, threads), blocked: rows.filter(isBlocked).length, open: inProgress(rows, threads) };
}

/** Work that hasn't landed: what the headline calls in progress. */
export function inProgress(rows: WorkRow[], threads: WorkThread[]): number {
  return rows.filter((r) => !isDone(r.f)).length + threads.filter((t) => !isSettled(t)).length;
}

const URGENCY: Record<Who, number> = { you: 0, running: 1, queued: 2, idle: 3, done: 4 };
const ASKED: Record<Need["kind"], number> = { decide: 0, ready: 1, approve: 2, failed: 3 };

/**
 * The one order of feature rows, on the Brief, All work, Features and the menu bar: waiting on you first, then running, then the rest.
 * Among what waits on you: questions, then ready to ship, then approvals, then what failed. Newest change first inside each.
 */
export function sortRows(rows: WorkRow[]): WorkRow[] {
  const asked = (r: WorkRow) => (r.who === "you" && r.need ? ASKED[r.need.kind] : 0);
  return [...rows].sort((a, b) => URGENCY[a.who] - URGENCY[b.who] || asked(a) - asked(b) || b.f.updated_ms - a.f.updated_ms);
}

/** `#123` for a pull request, else the branch the agent works on. */
export function branchOf(f: FeatureView): { pr: string | null; branch: string | null } {
  const pr = f.shipped?.url?.match(/\/pull\/(\d+)/)?.[1] ?? f.shipped?.url?.match(/\/merge_requests\/(\d+)/)?.[1];
  if (f.shipped?.url) return { pr: pr ? `#${pr}` : f.shipped.url, branch: null };
  return { pr: null, branch: f.last_run?.branch ?? null };
}
