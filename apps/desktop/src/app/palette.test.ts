import { describe, expect, it } from "vitest";
import type { LinkFound, SessionHit } from "@threadline/api-client";
import { domainHit, filterCommands, grouped, hitTarget, linkRows, mergeResults, score, SESSION_RANK, sessionRow, type Command } from "./palette";

const cmd = (label: string): Command => ({ id: label, label, group: "Actions", run: () => undefined });

describe("palette", () => {
  it("keeps quiet commands out until something is typed", () => {
    const list: Command[] = [
      { id: "a", label: "Settings", group: "Go to", run: () => undefined },
      { id: "b", label: "Settings: Notion", group: "Go to", quiet: true, run: () => undefined },
    ];
    expect(filterCommands(list, "").map((c) => c.id)).toEqual(["a"]);
    expect(filterCommands(list, "notion").map((c) => c.id)).toEqual(["b"]);
  });

  it("ranks prefix, then substring, then in-order letters", () => {
    expect(score("New feature", "new")).toBe(0);
    expect(score("Open design system", "design")).toBeGreaterThan(1);
    expect(score("Design system", "dsys")).toBe(3);
    expect(score("Inbox", "zz")).toBeNull();
    expect(filterCommands([cmd("Theme: Dark"), cmd("Design system"), cmd("Designs")], "des").map((c) => c.label)).toEqual(["Designs", "Design system"]);
  });
});

describe("mergeResults", () => {
  it("orders groups by their best fit and caps each group", () => {
    const go = (label: string): Command => ({ id: label, label, group: "Go to", run: () => undefined });
    const screen = (label: string, rank: number): Command => ({ id: `s-${label}`, label, group: "Screens", rank, run: () => undefined });
    const out = mergeResults([go("Settings"), go("Docs")], [screen("Profile settings", 75), screen("Settings", 100)], "settings");
    expect(out.map((c) => `${c.group}:${c.label}`)).toEqual(["Screens:Settings", "Screens:Profile settings", "Go to:Settings"]);
    expect(mergeResults([go("Docs")], [], "")).toHaveLength(1);
  });

  it("opens each kind of hit in its place", () => {
    const hit = { key: "docs/a.md", title: "Install", detail: "", anchor: "install", score: 80 };
    expect(hitTarget({ ...hit, kind: "heading" })).toEqual({ group: "Docs", to: { name: "docs", path: "docs/a.md", anchor: "install" } });
    expect(hitTarget({ ...hit, kind: "screen", key: "cart" })?.to).toEqual({ name: "screen", screen: "cart" });
    expect(hitTarget({ ...hit, kind: "feature" })).toBeNull();
  });

  it("shows a session by its title, with the repository when it is another one", () => {
    const hit = { repo: "/r/api", repo_name: "api", agent: "codex", id: "s1", title: " Shipping rates ", messages: [{ n: 1, role: "agent", at_ms: null, parts: [{ text: "…rate 0 for ", hit: false }, { text: "free shipping", hit: true }] }] } as unknown as SessionHit;
    expect(sessionRow(hit, "Untitled session", "/r/shop")).toEqual({ id: "session-/r/api-codex-s1", label: "Shipping rates", hint: "api · …rate 0 for free shipping" });
    expect(sessionRow({ ...hit, title: "", messages: [] }, "Untitled session", "/r/api")).toEqual({ id: "session-/r/api-codex-s1", label: "Untitled session", hint: "" });
  });

  it("lists sessions after what fits by name", () => {
    const session: Command = { id: "session-1", label: "Cart total", group: "Sessions", rank: SESSION_RANK, run: () => undefined };
    const merged = mergeResults([cmd("Open cart settings")], [session], "cart");
    expect(merged.map((c) => c.group)).toEqual(["Actions", "Sessions"]);
  });

  it("turns a pasted address into rows: the work tied to it, then starting from it", () => {
    const link = { kind: "pull_request", url: "https://github.com/acme/shop/pull/12", key: "#12", source: null, repo: "acme/shop" };
    const found = { link, features: [{ id: "FEAT-3", title: "Stack coupons" }], threads: [{ id: "pr:12", title: "Coupons" }], can_start: true } as unknown as LinkFound;
    const rows = linkRows(found, " https://github.com/acme/shop/pull/12/files ", (name) => `Start from ${name}`);
    expect(rows.map((r) => [r.label, r.tag, r.to])).toEqual([
      ["FEAT-3 · Stack coupons", "linked", { name: "feature", id: "FEAT-3" }],
      ["Coupons", "collected", { name: "thread", id: "pr:12" }],
      ["Start from #12", "start", { name: "new", link: "https://github.com/acme/shop/pull/12/files" }],
    ]);
    expect(rows[2]?.hint).toBe("github.com/acme/shop/pull/12");
    expect(linkRows({ ...found, features: [], threads: [], can_start: false }, "x", () => "")).toEqual([]);
  });

  it("opens a domain, and an endpoint inside its domain", () => {
    const base = { domain: "orders", domain_name: "Orders", file: null, line: 0 };
    expect(domainHit({ ...base, kind: "domain", label: "Orders", method: null, path: null }, 0)).toEqual({ label: "Orders", hint: "", to: { name: "domain", domain: "orders" }, rank: 88 });
    expect(domainHit({ ...base, kind: "endpoint", label: "GET /orders/{id}", method: "GET", path: "/orders/{id}" }, 1)).toEqual({ label: "GET /orders/{id}", hint: "Orders", to: { name: "domain", domain: "orders", method: "GET", path: "/orders/{id}" }, rank: 80 });
    expect(domainHit({ ...base, kind: "endpoint", label: "GET /health", method: "GET", path: "/health", file: "app/b.py" }, 1).to).toEqual({ name: "domain", domain: "orders", method: "GET", path: "/health", file: "app/b.py" });
    expect(domainHit({ ...base, kind: "table", label: "order_lines", method: null, path: null }, 30).rank).toBe(40);
  });
});

describe("grouped", () => {
  it("shows each group once, places before actions", () => {
    const c = (label: string, group: Command["group"]): Command => ({ id: label, label, group, run: () => undefined });
    const out = grouped([c("Next step", "Actions"), c("FEAT-1", "Features"), c("All work", "Go to"), c("Run all", "Actions"), c("Docs", "Go to")]);
    expect(out.map((x) => x.group)).toEqual(["Features", "Go to", "Go to", "Actions", "Actions"]);
    expect(out.map((x) => x.label)).toEqual(["FEAT-1", "All work", "Docs", "Next step", "Run all"]);
  });
});

describe("sessionRow", () => {
  it("never shows a message Threadline sent as the session's title or as what was said", () => {
    const hit = { repo: "/r/shop", repo_name: "shop", agent: "claude_code", id: "s1", title: "Name this chat from the user's first request.", messages: [{ n: 0, parts: [{ text: "Draft the spec from my request." }] }] } as unknown as Parameters<typeof sessionRow>[0];
    const row = sessionRow(hit, "Untitled session", "/r/shop");
    expect(row.label).toBe("Untitled session");
    expect(row.hint).toBe("Asked the agent to draft the spec");
  });
});
