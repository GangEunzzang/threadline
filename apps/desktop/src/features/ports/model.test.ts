import type { PortConflict, PortItem, PortParty } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { address, conflictShape, groupPorts, partyName, rowKey, spansRepos, uptime } from "./model";

const item = (over: Partial<PortItem>): PortItem => ({
  port: 4173, host: "*", url: "http://localhost:4173", pid: 10, process: "node", command: "node server.mjs", repo: "/r/shop", repo_name: "shop",
  feature: "FEAT-1", title: "Cart count", started_by: "preview", starter: "npm start", owner: "proc:x", uptime_s: 5, ...over,
});
const party = (over: Partial<PortParty>): PortParty => ({ repo: "/r/shop", repo_name: "shop", feature: "FEAT-1", title: null, claim: "listening", ...over });

describe("ports", () => {
  it("groups ports by feature, keeping the order the service gave", () => {
    const groups = groupPorts([item({}), item({ port: 5173, pid: 11 }), item({ feature: "FEAT-2", title: "Dark mode" }), item({ repo: "/r/api", repo_name: "api" })]);
    expect(groups.map((g) => [g.repoName, g.feature, g.items.length])).toEqual([["shop", "FEAT-1", 2], ["shop", "FEAT-2", 1], ["api", "FEAT-1", 1]]);
    expect(new Set(groups.flatMap((g) => g.items.map(rowKey))).size).toBe(4);
  });

  it("writes addresses and uptime compactly", () => {
    expect(address({ host: "*", port: 4173 })).toBe("*:4173");
    expect(address({ host: "::1", port: 3000 })).toBe("[::1]:3000");
    expect([uptime(null), uptime(42), uptime(61), uptime(7200), uptime(200_000)]).toEqual(["–", "42s", "1m", "2h", "2d"]);
  });

  it("picks the sentence for a conflict", () => {
    const c = (parties: PortParty[]): PortConflict => ({ port: 4173, parties });
    expect(conflictShape(c([party({}), party({ feature: "FEAT-2", claim: "preview" })]))?.kind).toBe("preview");
    expect(conflictShape(c([party({}), party({ feature: "FEAT-2", claim: "refused" }), party({ feature: "FEAT-3", claim: "preview" })]))).toMatchObject({ kind: "refused", more: 1 });
    expect(conflictShape(c([party({}), party({ feature: "FEAT-2" })]))?.kind).toBe("both");
    expect(conflictShape(c([party({ claim: "preview" }), party({ feature: "FEAT-2", claim: "preview" })]))).toBeNull();
    expect(spansRepos(c([party({}), party({ feature: "FEAT-2" })]))).toBe(false);
    expect(spansRepos(c([party({}), party({ repo: "/r/api", repo_name: "api" })]))).toBe(true);
    expect([partyName(party({}), false), partyName(party({}), true), partyName(party({ feature: null }), false)]).toEqual(["FEAT-1", "shop FEAT-1", "shop"]);
  });
});
