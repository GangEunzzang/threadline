import type { LinearIssue, LinearView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { applyPatch, columns, flat, grouped, inTab, matches, NO_FILTERS, overlay, push, settle, stateFor, type Pending } from "./model";

const NOW = 1_800_000_000_000;

function issue(id: string, over: Partial<LinearIssue> = {}): LinearIssue {
  return { id, key: `ABC-${id}`, number: Number(id), title: `Issue ${id}`, url: "", priority: 0, estimate: null, sort_order: 0, branch: "", due: null, labels: [], created_ms: NOW, updated_ms: NOW, done_ms: null, archived: false, state: "todo", team: "t1", assignee: null, creator: null, cycle: null, project: null, parent: null, ...over };
}

const state = (id: string, name: string, kind: LinearView["teams"][number]["states"][number]["kind"], position: number) => ({ id, name, kind, color: "#888888", position });

function view(issues: LinearIssue[]): LinearView {
  return {
    link: "connected",
    workspace: { name: "Acme", url_key: "acme", me: "u1" },
    people: [],
    teams: [
      { id: "t1", key: "ABC", name: "Product", cycles_enabled: true, estimates: true, active_cycle: "c1", states: [state("back", "Backlog", "backlog", 0), state("todo", "Todo", "unstarted", 1), state("prog", "In Progress", "started", 2), state("review", "In Review", "started", 3), state("done", "Done", "completed", 4), state("cancel", "Canceled", "canceled", 5)], labels: [], members: [], cycles: [] },
      { id: "t2", key: "OPS", name: "Platform", cycles_enabled: false, estimates: false, active_cycle: null, states: [state("o-todo", "Todo", "unstarted", 0), state("o-prog", "In progress", "started", 1), state("o-done", "Done", "completed", 2)], labels: [], members: [], cycles: [] },
    ],
    picked: ["t1", "t2"],
    labels: [],
    projects: [],
    issues,
    synced_ms: NOW,
    syncing: false,
    problem: null,
    github: false,
    auto: {},
    moves: [],
  };
}

describe("optimistic edits", () => {
  it("shows an edit at once and drops it when Linear refuses", () => {
    const base = view([issue("1"), issue("2")]);
    let pending: Pending = push({}, "1", 1, { state: "prog", priority: 2 });
    expect(overlay(base, pending).issues[0]).toMatchObject({ state: "prog", priority: 2 });
    expect(overlay(base, pending).issues[1]).toBe(base.issues[1]);
    pending = settle(pending, "1", 1);
    expect(pending).toEqual({});
    expect(overlay(base, pending)).toBe(base);
  });

  it("keeps a later edit when an earlier one is refused", () => {
    const base = view([issue("1", { assignee: "u2" })]);
    let pending = push({}, "1", 1, { state: "prog" });
    pending = push(pending, "1", 2, { clear: ["assignee"] });
    expect(overlay(base, pending).issues[0]).toMatchObject({ state: "prog", assignee: null });
    pending = settle(pending, "1", 1);
    expect(overlay(base, pending).issues[0]).toMatchObject({ state: "todo", assignee: null });
  });

  it("lays unanswered edits over a fresh read from Linear", () => {
    const pending = push({}, "1", 7, { labels: ["bug"] });
    const fresh = view([issue("1", { title: "Renamed by a teammate" })]);
    expect(overlay(fresh, pending).issues[0]).toMatchObject({ title: "Renamed by a teammate", labels: ["bug"] });
  });

  it("applies clears and leaves the description out of the row", () => {
    const next = applyPatch(issue("1", { cycle: "c1", estimate: 3 }), { description: "text", estimate: 5, clear: ["cycle"] });
    expect(next).toMatchObject({ cycle: null, estimate: 5 });
    expect("description" in next).toBe(false);
  });
});

describe("grouping", () => {
  it("orders the list like Linear and the board like the workflow", () => {
    const v = view([]);
    expect(columns(v, "list").map((c) => c.name)).toEqual(["In Review", "In Progress", "Todo", "Backlog", "Done", "Canceled"]);
    expect(columns(v, "board").map((c) => c.name)).toEqual(["Backlog", "Todo", "In Progress", "In Review", "Done", "Canceled"]);
  });

  it("puts two teams' same status in one group and maps a column back to each team's state", () => {
    const a = issue("1", { state: "prog" });
    const b = issue("2", { team: "t2", state: "o-prog" });
    const groups = grouped(view([a, b]), "all", null, NO_FILTERS, "list", NOW);
    expect(groups.map((g) => [g.column.name, g.issues.length])).toEqual([["In Progress", 2]]);
    const v = view([a, b]);
    expect(stateFor(v, b, "completed:done")).toBe("o-done");
    expect(stateFor(v, b, "started:in review")).toBeNull();
  });

  it("sorts urgent first and no priority last", () => {
    const groups = grouped(view([issue("1"), issue("2", { priority: 3 }), issue("3", { priority: 1 })]), "all", null, NO_FILTERS, "list", NOW);
    expect(flat(groups).map((i) => i.id)).toEqual(["3", "2", "1"]);
  });

  it("keeps empty columns on the board but not empty groups in the list", () => {
    const v = view([issue("1")]);
    expect(grouped(v, "all", null, NO_FILTERS, "list", NOW).map((g) => g.column.name)).toEqual(["Todo"]);
    expect(grouped(v, "all", null, NO_FILTERS, "board", NOW).map((g) => g.column.name)).toEqual(["Backlog", "Todo", "In Progress", "In Review", "Done"]);
  });
});

describe("tabs and filters", () => {
  const v = view([]);
  it("picks issues for each tab", () => {
    expect(inTab(v, issue("1", { assignee: "u1" }), "mine", null, NOW)).toBe(true);
    expect(inTab(v, issue("1", { assignee: "u2" }), "mine", null, NOW)).toBe(false);
    expect(inTab(v, issue("1", { assignee: "u1", state: "done", done_ms: NOW - 30 * 86_400_000 }), "mine", null, NOW)).toBe(false);
    expect(inTab(v, issue("1", { cycle: "c1" }), "cycle", null, NOW)).toBe(true);
    expect(inTab(v, issue("1", { cycle: "c0" }), "cycle", null, NOW)).toBe(false);
    expect(inTab(v, issue("1", { state: "back" }), "backlog", null, NOW)).toBe(true);
    expect(inTab(v, issue("1", { project: "p1" }), "project", "p1", NOW)).toBe(true);
    expect(inTab(v, issue("1", { project: "p1" }), "project", null, NOW)).toBe(false);
  });

  it("searches the title and the key and filters by person, label and priority", () => {
    const i = issue("12", { title: "Bulk export of orders", assignee: "u2", labels: ["bug"], priority: 2 });
    expect(matches(i, { ...NO_FILTERS, q: "EXPORT" })).toBe(true);
    expect(matches(i, { ...NO_FILTERS, q: "abc-12" })).toBe(true);
    expect(matches(i, { ...NO_FILTERS, q: "refund" })).toBe(false);
    expect(matches(i, { ...NO_FILTERS, assignees: ["u1"] })).toBe(false);
    expect(matches(issue("1"), { ...NO_FILTERS, assignees: [""] })).toBe(true);
    expect(matches(i, { ...NO_FILTERS, labels: ["bug", "feat"], priorities: [2] })).toBe(true);
  });
});
