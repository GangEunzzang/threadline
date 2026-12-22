import type { LinearEvent, LinearView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { tr } from "../../shared/i18n";
import { eventLine } from "./IssueThread";
import { text } from "./text";

const view = {
  people: [{ id: "u1", name: "Ada Lovelace", handle: "ada", email: "", avatar: null, active: true }],
  teams: [{ id: "t1", key: "ABC", name: "Product", cycles_enabled: true, estimates: true, active_cycle: "c1", states: [{ id: "todo", name: "Todo", kind: "unstarted", color: "", position: 0 }, { id: "prog", name: "In Progress", kind: "started", color: "", position: 1 }], labels: [{ id: "l1", name: "Bug", color: "" }], members: [], cycles: [{ id: "c1", number: 12, name: null, starts_ms: 0, ends_ms: 0 }] }],
  labels: [],
  projects: [{ id: "p1", name: "Exports", color: "", url: "", status: "started", teams: [] }],
} as unknown as LinearView;

const line = (change: LinearEvent["change"], actor: string | null = "u1") => eventLine(view, { id: "e", at_ms: 0, actor, change }, tr(text));

describe("history in words", () => {
  it("says who did what", () => {
    expect(line({ kind: "state", from: "todo", to: "prog" })).toBe("Ada Lovelace moved this from Todo to In Progress");
    expect(line({ kind: "state", from: null, to: "todo" })).toBe("Ada Lovelace set the status to Todo");
    expect(line({ kind: "assignee", from: null, to: "u1" })).toBe("Ada Lovelace assigned this to Ada Lovelace");
    expect(line({ kind: "assignee", from: "u1", to: null })).toBe("Ada Lovelace removed the assignee");
    expect(line({ kind: "priority", from: 0, to: 1 })).toBe("Ada Lovelace set the priority to Urgent");
    expect(line({ kind: "cycle", from: null, to: "c1" })).toBe("Ada Lovelace moved this to Cycle 12");
    expect(line({ kind: "project", from: null, to: "p1" })).toBe("Ada Lovelace moved this to project Exports");
    expect(line({ kind: "labels", added: ["l1"], removed: [] })).toBe("Ada Lovelace added Bug");
    expect(line({ kind: "estimate", from: null, to: 5 })).toBe("Ada Lovelace set the estimate to 5 points");
  });

  it("does not name someone it does not know", () => {
    expect(line({ kind: "description" }, null)).toBe("Someone edited the description");
  });
});
