import type { LinearField, LinearIssue, LinearPatch, LinearState, LinearStateKind, LinearTeam, LinearView } from "@threadline/api-client";
import { stateOf } from "../../entities/linear";

export { stateOf };

export type Tab = "mine" | "cycle" | "backlog" | "all" | "project";
export type Layout = "list" | "board";
export type Filters = { q: string; assignees: string[]; labels: string[]; priorities: number[] };
export const NO_FILTERS: Filters = { q: "", assignees: [], labels: [], priorities: [] };
/** Stands for "nobody" in the assignee filter. */
export const NOBODY = "";

const CLEARS: Record<LinearField, keyof LinearIssue> = { assignee: "assignee", cycle: "cycle", project: "project", estimate: "estimate", parent: "parent", due: "due" };

/** The issue as it will read once Linear has taken the patch. */
export function applyPatch(issue: LinearIssue, patch: LinearPatch): LinearIssue {
  const next: LinearIssue = { ...issue };
  for (const [k, v] of Object.entries(patch)) if (k !== "clear" && k !== "description" && v !== undefined) (next as Record<string, unknown>)[k] = v;
  for (const f of patch.clear ?? []) (next as Record<string, unknown>)[CLEARS[f]] = null;
  return next;
}

/** Edits sent to Linear and not answered yet, oldest first, per issue. */
export type Pending = Record<string, { token: number; patch: LinearPatch }[]>;

export function push(pending: Pending, id: string, token: number, patch: LinearPatch): Pending {
  return { ...pending, [id]: [...(pending[id] ?? []), { token, patch }] };
}

/** Drops one edit, answered or refused. A refused edit simply stops being shown: what Linear has comes back. */
export function settle(pending: Pending, id: string, token: number): Pending {
  const rest = (pending[id] ?? []).filter((p) => p.token !== token);
  const others = Object.fromEntries(Object.entries(pending).filter(([k]) => k !== id));
  return rest.length ? { ...others, [id]: rest } : others;
}

/** What Linear last said, with every unanswered edit laid over it. */
export function overlay(view: LinearView, pending: Pending): LinearView {
  if (!Object.keys(pending).length) return view;
  return { ...view, issues: view.issues.map((i) => (pending[i.id] ?? []).reduce((issue, p) => applyPatch(issue, p.patch), i)) };
}

export const picked = (view: LinearView): LinearTeam[] => view.teams.filter((t) => view.picked.includes(t.id));

/** One status across teams: two teams' "In Progress" are one group and one board column. */
export type Column = { key: string; name: string; kind: LinearStateKind; color: string; position: number };

const keyOf = (s: LinearState) => `${s.kind}:${s.name.trim().toLowerCase()}`;

const BOARD_ORDER: LinearStateKind[] = ["triage", "backlog", "unstarted", "started", "completed", "canceled"];
const LIST_ORDER: LinearStateKind[] = ["triage", "started", "unstarted", "backlog", "completed", "canceled"];

export function columns(view: LinearView, layout: Layout): Column[] {
  const seen = new Map<string, Column>();
  for (const t of picked(view)) for (const s of t.states) if (!seen.has(keyOf(s))) seen.set(keyOf(s), { key: keyOf(s), name: s.name, kind: s.kind, color: s.color, position: s.position });
  const order = layout === "board" ? BOARD_ORDER : LIST_ORDER;
  const startedFirst = layout === "list";
  return [...seen.values()].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind) || (startedFirst && a.kind === "started" ? b.position - a.position : a.position - b.position));
}

export function columnOf(view: LinearView, issue: LinearIssue): string {
  const s = stateOf(view, issue);
  return s ? keyOf(s) : "";
}

/** The state in the issue's own team that a column stands for; null when that team has no such status. */
export function stateFor(view: LinearView, issue: LinearIssue, column: string): string | null {
  return view.teams.find((t) => t.id === issue.team)?.states.find((s) => keyOf(s) === column)?.id ?? null;
}

const RECENT_MS = 14 * 86_400_000;

export function inTab(view: LinearView, issue: LinearIssue, tab: Tab, project: string | null, now = Date.now()): boolean {
  const kind = stateOf(view, issue)?.kind;
  const closedLongAgo = (kind === "completed" || kind === "canceled") && now - (issue.done_ms ?? issue.updated_ms) > RECENT_MS;
  switch (tab) {
    case "mine":
      return issue.assignee === view.workspace?.me && !closedLongAgo;
    case "cycle":
      return !!issue.cycle && picked(view).some((t) => t.active_cycle === issue.cycle);
    case "backlog":
      return kind === "backlog" || kind === "triage";
    case "project":
      return !!project && issue.project === project;
    default:
      return !closedLongAgo;
  }
}

export function matches(issue: LinearIssue, f: Filters): boolean {
  const q = f.q.trim().toLowerCase();
  if (q && !issue.title.toLowerCase().includes(q) && !issue.key.toLowerCase().includes(q)) return false;
  if (f.assignees.length && !f.assignees.includes(issue.assignee ?? NOBODY)) return false;
  if (f.labels.length && !f.labels.some((l) => issue.labels.includes(l))) return false;
  if (f.priorities.length && !f.priorities.includes(issue.priority)) return false;
  return true;
}

export const filterCount = (f: Filters) => f.assignees.length + f.labels.length + f.priorities.length;

/** Urgent first, no priority last, then the newest change. */
function byPriority(a: LinearIssue, b: LinearIssue): number {
  const rank = (p: number) => (p === 0 ? 5 : p);
  return rank(a.priority) - rank(b.priority) || b.updated_ms - a.updated_ms || a.number - b.number;
}

export type Group = { column: Column; issues: LinearIssue[] };

/** The tab's issues that pass the filters, by status. The list drops empty statuses; the board keeps every column a card can be dropped on. */
export function grouped(view: LinearView, tab: Tab, project: string | null, filters: Filters, layout: Layout, now = Date.now()): Group[] {
  const shown = view.issues.filter((i) => inTab(view, i, tab, project, now) && matches(i, filters));
  const groups = columns(view, layout).map((column) => ({ column, issues: shown.filter((i) => columnOf(view, i) === column.key).sort(byPriority) }));
  if (layout === "list") return groups.filter((g) => g.issues.length);
  return groups.filter((g) => g.issues.length || (g.column.kind !== "triage" && g.column.kind !== "canceled"));
}

export const flat = (groups: Group[]): LinearIssue[] => groups.flatMap((g) => g.issues);

export const PRIORITIES = [0, 1, 2, 3, 4] as const;

/** Labels an issue of this team can carry: the workspace's and the team's own. */
export function labelsFor(view: LinearView, team: string) {
  return [...view.labels, ...(view.teams.find((t) => t.id === team)?.labels ?? [])];
}

export function labelOf(view: LinearView, id: string) {
  return view.labels.find((l) => l.id === id) ?? view.teams.flatMap((t) => t.labels).find((l) => l.id === id);
}

/** Where a team's issue goes when its pull request opens: a started status named for review, else the last started one. Mirrors the daemon's rule. */
export function reviewState(team: LinearTeam): LinearState | undefined {
  const started = team.states.filter((s) => s.kind === "started");
  return started.find((s) => s.name.toLowerCase().includes("review")) ?? [...started].sort((a, b) => b.position - a.position)[0];
}

/** Where it goes when its work merged: the first completed status. */
export function doneState(team: LinearTeam): LinearState | undefined {
  return team.states.filter((s) => s.kind === "completed").sort((a, b) => a.position - b.position)[0];
}
