import type { DomainAreaView, DomainCard, Table } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { areaLabel } from "./domainText";
import { compareAreas, isCodeArea, sortAreas } from "../../../shared/areaLabel";
import { areaSpan, changeCounts, packAreas, counts, coverage, coveragePercent, diagram, filterAreas, mapMode, pageCounts, touched } from "./model";

const card = (id: string, over: Partial<DomainCard> = {}): DomainCard => ({ id, name: id, area: "A", dirs: [], locked: false, endpoints: 1, tables: 0, jobs: 0, files: 1, tests: 0, docs: 0, docs_stale: 0, covered: 0, coverable: 0, commits: 0, changed_ms: null, mark: null, fresh: 0, ...over });
const areas: DomainAreaView[] = [
  { name: "Billing", domains: [card("invoices", { docs: 2, commits: 3, covered: 3, coverable: 12 }), card("payments")] },
  { name: "Other", domains: [card("health", { commits: 1 })] },
];

describe("domain map filters", () => {
  it("keeps the domains a filter names and drops areas left empty", () => {
    expect(filterAreas(areas, "changed", null).map((a) => [a.name, a.domains.map((d) => d.id)])).toEqual([["Billing", ["invoices"]], ["Other", ["health"]]]);
    expect(filterAreas(areas, "noDocs", "Billing").map((a) => a.domains.map((d) => d.id))).toEqual([["payments"]]);
    expect(filterAreas(areas, "all", "Nowhere")).toEqual([]);
    expect(counts(areas)).toEqual({ all: 3, areas: 2, changed: 2, noDocs: 2 });
  });

  it("finds a domain by its name, id or folder", () => {
    const found = [{ name: "Billing", domains: [card("invoices", { name: "Invoices", dirs: ["api/invoices"] }), card("refund-requests", { name: "Refund requests", dirs: ["app/refunds"] })] }];
    expect(filterAreas(found, "all", null, " REFUND ").map((a) => a.domains.map((d) => d.id))).toEqual([["refund-requests"]]);
    expect(filterAreas(found, "all", null, "api/inv").map((a) => a.domains.map((d) => d.id))).toEqual([["invoices"]]);
    expect(filterAreas(found, "all", null, "nothing")).toEqual([]);
  });

  it("names its own groups in the app's language and leaves names from the code alone", () => {
    expect([areaLabel("Other", "ko"), areaLabel("Accounts and access", "ko"), areaLabel("Other", "en")]).toEqual(["기타", "계정과 권한", "Other"]);
    expect(areaLabel("Order", "ko")).toBe("Order");
    const named = ["Other", "Platform", "Order", "Content"].map((name) => ({ name, domains: [] }));
    expect(sortAreas(named, (a) => a.name, "en").map((a) => a.name)).toEqual(["Content", "Platform", "Order", "Other"]);
    expect(sortAreas(["Other", "crm", "Platform", "고객 관리", "Branch", "Accounts and access", "Content"], (a) => a, "ko")).toEqual(["Accounts and access", "Content", "Platform", "고객 관리", "Branch", "crm", "Other"]);
    expect(compareAreas("Other", "zebra", "ko")).toBeGreaterThan(0);
    expect([isCodeArea("Order"), isCodeArea("ai-usage"), isCodeArea("Platform"), isCodeArea("Customer care"), isCodeArea("고객")]).toEqual([true, true, false, false, false]);
  });

  it("counts the map once and gives short areas only the columns they fill", () => {
    expect(counts(areas)).toEqual({ all: 3, areas: 2, changed: 2, noDocs: 2 });
    expect([1, 2, 3, 4, 9].map((n) => areaSpan(n, 4))).toEqual([1, 2, 3, "row", "row"]);
    expect(areaSpan(2, 2)).toBe("row");
    const sized = (name: string, n: number) => ({ name, domains: Array.from({ length: n }) });
    const list = [sized("a", 10), sized("b", 2), sized("c", 3), sized("d", 3), sized("e", 2), sized("f", 4), sized("g", 1), sized("Other", 1)];
    const kind = (a: { name: string }) => (a.name === "Other" ? 3 : a.name === "g" ? 2 : 0);
    expect(packAreas(list, 4, undefined, kind).map((a) => a.name)).toEqual(["a", "b", "e", "c", "d", "f", "g", "Other"]);
    expect(packAreas(list, 4).map((a) => a.name)).toEqual(["a", "b", "e", "c", "g", "d", "Other", "f"]);
    expect(packAreas(list, 1).map((a) => a.name)).toEqual(list.map((a) => a.name));
    expect(packAreas(list, 4, (a) => a.name === "e", kind).map((a) => a.name)).toEqual(["a", "b", "c", "d", "e", "f", "g", "Other"]);
  });

  it("counts a domain page's rules and work from the rows it shows", () => {
    const work = Array.from({ length: 120 }, (_, i) => ({ commit: `c${i}`, pr: null, feature: null, title: `Change ${i}`, at_ms: i, author: "a", files: 1 }));
    expect(pageCounts({ rules: [], rules_everywhere: 14, work, work_total: 120 })).toEqual({ rules: 0, everywhere: 14, work: 120, workHidden: 0 });
    expect(pageCounts({ rules: [], rules_everywhere: 0, work: work.slice(0, 100), work_total: 230 })).toEqual({ work: 230, workHidden: 130, rules: 0, everywhere: 0 });
  });

  it("measures coverage without dividing by nothing", () => {
    expect(coverage(card("invoices", { covered: 3, coverable: 12 }))).toBe(0.25);
    expect(coverage(card("x"))).toBe(0);
    expect(coverage(card("x", { covered: 9, coverable: 3 }))).toBe(1);
    expect([coveragePercent(card("x", { covered: 3, coverable: 12 })), coveragePercent(card("x", { covered: 1, coverable: 300 })), coveragePercent(card("x"))]).toEqual([25, null, 0]);
  });
});

describe("which map shows", () => {
  it("shows screens until domains are known, then domains, or both", () => {
    expect(mapMode(undefined, true)).toBe("screens");
    expect(mapMode(undefined, false)).toBe("wait");
    expect(mapMode({ kind: "ui", exists: false, scanning: false }, false)).toBe("screens");
    expect(mapMode({ kind: "unknown", exists: false, scanning: true }, false)).toBe("wait");
    expect(mapMode({ kind: "unknown", exists: false, scanning: true }, true)).toBe("screens");
    expect(mapMode({ kind: "backend", exists: true, scanning: false }, false)).toBe("domains");
    expect(mapMode({ kind: "both", exists: true, scanning: false }, false)).toBe("both");
    expect(mapMode({ kind: "backend", exists: true, scanning: false }, true)).toBe("both");
  });
});

describe("updates", () => {
  it("counts changes and lists the domains they touched", () => {
    const change = (kind: "added" | "removed" | "changed", domain: string) => ({ kind, part: "endpoint" as const, domain, domain_name: domain.toUpperCase(), label: "GET /x", causes: [] });
    const update = { id: 1, at_ms: 0, causes: [], changes: [change("added", "orders"), change("added", "orders"), change("removed", "carts"), change("changed", "orders")], more: 0, seen: false };
    expect(changeCounts(update.changes)).toEqual({ added: 2, removed: 1, changed: 1 });
    expect(touched(update)).toEqual([{ id: "orders", name: "ORDERS", n: 3 }, { id: "carts", name: "CARTS", n: 1 }]);
  });
});

describe("relations picture", () => {
  const table = (name: string, to: string[]): Table => ({ name, entity: name, file: "f", line: 1, columns: 1, relations: to.map((t) => ({ to: t, kind: "belongs_to" })) });

  it("puts the domain's tables on the left and what they point at outside on the right", () => {
    const d = diagram([table("invoices", ["customers", "invoice_lines"]), table("invoice_lines", ["invoices"])]);
    expect(d.nodes.map((n) => [n.name, n.own, n.x > 100])).toEqual([["invoices", true, false], ["invoice_lines", true, false], ["customers", false, true]]);
    expect(d.edges.map((e) => `${e.from}>${e.to}`)).toEqual(["invoices>customers", "invoices>invoice_lines"]);
    expect(Math.min(...d.nodes.map((n) => n.x))).toBeGreaterThan(0);
    expect(d.more).toBe(0);
    expect(d.height).toBeGreaterThan(0);
  });

  it("draws nothing for no tables and caps a big domain", () => {
    expect(diagram([]).nodes).toEqual([]);
    const many = Array.from({ length: 30 }, (_, i) => table(`t${i}`, ["users"]));
    const d = diagram(many);
    expect([d.nodes.filter((n) => n.own).length, d.more]).toEqual([14, 16]);
  });

  it("leaves out tables that point nowhere and are pointed at by nothing", () => {
    const d = diagram([table("orders", ["customers"]), table("order_notes", ["orders"]), table("audit_log", []), table("settings", [])]);
    expect(d.nodes.filter((n) => n.own).map((n) => n.name)).toEqual(["orders", "order_notes"]);
    expect([d.unrelated, d.more]).toEqual([2, 0]);
  });
});
