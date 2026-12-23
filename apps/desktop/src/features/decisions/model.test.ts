import type { Decision } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { byMonth, counts, filter, quotedRows, sourceRoute, tone } from "./model";

const d = (path: string, more: Partial<Decision> = {}): Decision => ({ path, number: null, title: path, status: "accepted", date: null, areas: [], supersedes: [], superseded_by: [], context: "", decision: "", consequences: "", ...more });

describe("decisions model", () => {
  const list = [
    d("docs/decisions/0003-use-the-outbox.md", { title: "Use the outbox", date: "2025-12-20", areas: ["Notification"], decision: "Retries go through the outbox table" }),
    d("docs/decisions/0002-retry-in-process.md", { title: "Retry in process", date: "2025-12-02", status: "superseded", areas: ["Notification"] }),
    d("docs/decisions/0001-soft-delete.md", { title: "Soft-delete orders", date: "2025-11-14", areas: ["Orders"] }),
    d("docs/decisions/notes.md"),
  ];

  it("filters by words, status and area", () => {
    expect(filter(list, "outbox table", "all", "").map((x) => x.title)).toEqual(["Use the outbox"]);
    expect(filter(list, "", "superseded", "").map((x) => x.title)).toEqual(["Retry in process"]);
    expect(filter(list, "", "all", "orders").map((x) => x.title)).toEqual(["Soft-delete orders"]);
  });

  it("groups by month in the order given", () => {
    expect(byMonth(list).map((g) => [g.month, g.items.length])).toEqual([["2025-12", 2], ["2025-11", 1], ["", 1]]);
  });

  it("counts statuses and colours them", () => {
    expect(counts(list)).toMatchObject({ all: 4, accepted: 3, superseded: 1 });
    expect([tone("accepted"), tone("proposed"), tone("deprecated")]).toEqual(["ok", "you", "neutral"]);
  });

  it("knows where a proposal came from", () => {
    expect(sourceRoute("feature:FEAT-2")).toEqual({ name: "feature", id: "FEAT-2" });
    expect(sourceRoute("https://github.com/acme/api/pull/3")).toEqual({ url: "https://github.com/acme/api/pull/3" });
    expect(sourceRoute(null)).toBeNull();
  });

  it("lays a caught decision out as what was said, the decision first and said once", () => {
    const same = quotedRows({ title: "Yes, do both", decision: "Yes, do both.", context: "Split the routers and move the endpoints?", consequences: "" }, "spec");
    expect(same.map((r) => [r.part, r.lead])).toEqual([["decision", true], ["question", false]]);
    const longer = quotedRows({ title: "Change every caller", decision: "Change every caller and leave no re-exports behind", context: "Why", consequences: "One import path" }, "session");
    expect(longer.map((r) => r.part)).toEqual(["decision", "context", "consequences"]);
    const apart = quotedRows({ title: "Use the outbox", decision: "Retries go through the outbox table", context: "", consequences: "" }, "feature");
    expect(apart.map((r) => [r.part, r.text, r.lead])).toEqual([["fieldTitle", "Use the outbox", true], ["decision", "Retries go through the outbox table", false]]);
    expect(quotedRows({ title: "Use the outbox", decision: "", context: "", consequences: "" }, "feature").map((r) => r.part)).toEqual(["decision"]);
  });
});
