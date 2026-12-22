import type { EndpointCaller, ImpactView, LinkedRepoView, ScreenUse } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { groupUses, impactHeadline, linkLine } from "./model";

const use = (over: Partial<ScreenUse>): ScreenUse => ({ method: "GET", path: "/a", file: "src/a.ts", line: 1, state: "known", repo: "ledger", repo_path: "/c/ledger", domain: "invoices", domain_name: "Invoices", ...over });
const caller = (over: Partial<EndpointCaller> = {}): EndpointCaller => ({ repo: "web", repo_path: "/c/web", name: "Invoices", screen: "invoices", file: "src/api.ts", line: 3, ...over });
const impact = (over: Partial<ImpactView>): ImpactView => ({ base: "abc1234", changes: [], broken: [], screens: 0, checked: ["web"], scanning: false, applies: true, ...over });
const repo = (over: Partial<LinkedRepoView>): LinkedRepoView => ({ path: "/c/web", name: "web", available: true, scanning: false, endpoints: 0, calls: 0, matched: 0, missing: 0, screens: 0, ...over });

describe("groupUses", () => {
  it("puts calls nothing answers first, then each backend, then the rest", () => {
    const g = groupUses([use({ path: "/a" }), use({ path: "/gone", state: "missing" }), use({ path: "/b", repo: "auth" }), use({ path: "/c" }), use({ path: "/x", state: "elsewhere", repo: null })]);
    expect(g.missing.map((u) => u.path)).toEqual(["/gone"]);
    expect(g.known.map((k) => [k.repo, k.uses.map((u) => u.path)])).toEqual([["ledger", ["/a", "/c"]], ["auth", ["/b"]]]);
    expect(g.elsewhere.map((u) => u.path)).toEqual(["/x"]);
  });
});

describe("impactHeadline", () => {
  const removed = { kind: "removed" as const, method: "GET", path: "/a", detail: null, file: "api/a.py", line: 2 };
  it("says nothing when no endpoint moved and no call misses", () => {
    expect(impactHeadline(impact({}))).toBeNull();
    expect(impactHeadline(impact({ applies: false, changes: [{ ...removed, callers: [] }] }))).toBeNull();
  });
  it("asks for a connection when endpoints changed and nothing is connected", () => {
    expect(impactHeadline(impact({ checked: [], changes: [{ ...removed, callers: [] }] }))).toEqual({ kind: "unlinked", endpoints: 1 });
  });
  it("is clear when the connected repositories call none of the changed endpoints", () => {
    expect(impactHeadline(impact({ changes: [{ ...removed, callers: [] }] }))).toEqual({ kind: "clear" });
  });
  it("counts the endpoints, screens and calls reached", () => {
    const v = impact({ screens: 2, changes: [{ ...removed, callers: [caller(), caller({ screen: "invoice", name: "Invoice" })] }, { ...removed, path: "/b", callers: [] }], broken: [{ method: "GET", path: "/x", backend: "ledger", caller: caller() }] });
    expect(impactHeadline(v)).toEqual({ kind: "reached", endpoints: 1, screens: 2, callers: 2, broken: 1 });
  });
});

describe("linkLine", () => {
  it("names the side by what was found", () => {
    expect(linkLine(repo({ available: false }))).toBe("unavailable");
    expect(linkLine(repo({ scanning: true, calls: 3 }))).toBe("reading");
    expect(linkLine(repo({ endpoints: 4 }))).toBe("backend");
    expect(linkLine(repo({ calls: 4 }))).toBe("client");
    expect(linkLine(repo({ calls: 4, endpoints: 2 }))).toBe("both");
    expect(linkLine(repo({}))).toBe("none");
  });
});
