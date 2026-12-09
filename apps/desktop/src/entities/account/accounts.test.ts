import type { AccountsView, AccountView, LimitWindow, UsageReport } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { accountLine } from "./AccountParts";
import { accountName, accountState, binding, moved, nextAccount } from "./accounts";

const w = (kind: LimitWindow["kind"], used: number, resets: number | null = 1): LimitWindow => ({ kind, scope: null, used_percent: used, resets_ms: resets, minutes: kind === "five_hour" ? 300 : 10080 });

const usage = (windows: LimitWindow[], status: UsageReport["status"] = "ok"): UsageReport => ({ agent: "codex", status, windows, plan: "Pro", source: "account", checked_ms: 0, detail: null });

const account = (id: string, extra: Partial<AccountView> = {}): AccountView => ({
  id,
  agent: "codex",
  email: `${id}@work.dev`,
  org: null,
  plan: "Pro",
  system: id === "system",
  default: false,
  pending: false,
  ready: true,
  usage: usage([w("five_hour", 8), w("weekly", 30)]),
  blocked_until: null,
  dir: null,
  ...extra,
});

const view = (accounts: AccountView[], auto_switch = true): AccountsView => ({ accounts, prefs: { auto_switch, auto_continue: true, note_switch: true } });

describe("accounts", () => {
  it("names each account's state the way the list shows it", () => {
    expect(accountState(account("a", { default: true }))).toBe("in_use");
    expect(accountState(account("a"))).toBe("ready");
    expect(accountState(account("a", { ready: false, blocked_until: 5 }))).toBe("limit");
    expect(accountState(account("a", { ready: false, usage: usage([], "signed_out") }))).toBe("signed_out");
    expect(accountState(account("a", { pending: true, ready: false, email: null }))).toBe("pending");
  });

  it("shows the limit that runs out first", () => {
    expect(binding(account("a"))?.kind).toBe("weekly");
    expect(binding(account("a", { usage: usage([], "api_key") }))).toBeUndefined();
  });

  it("names an account by email, else by agent and place", () => {
    const all = [account("system", { email: null }), account("b", { email: null })];
    expect(accountName(all[0]!, "Codex", all)).toBe("Codex");
    expect(accountName(all[1]!, "Codex", all)).toBe("Codex 2");
    expect(accountName(account("c"), "Codex", all)).toBe("c@work.dev");
  });

  it("picks the feature's account, or the next ready one when it's used up", () => {
    const list = [account("system", { default: true, ready: false, blocked_until: 9 }), account("work"), account("side", { ready: false })];
    expect(nextAccount(view(list), { accounts: [] }, "codex")?.id).toBe("work");
    expect(nextAccount(view(list, false), { accounts: [] }, "codex")?.id).toBe("system");
    expect(nextAccount(view(list), { accounts: [{ agent: "codex", account: "work" }] }, "codex")?.id).toBe("work");
    expect(nextAccount(view(list), { accounts: [] }, "claude_code")).toBeUndefined();
  });

  it("moves a dragged account to where it was dropped", () => {
    expect(moved(["a", "b", "c"], "a", "c")).toEqual(["b", "c", "a"]);
    expect(moved(["a", "b", "c"], "c", "a")).toEqual(["c", "a", "b"]);
    expect(moved(["a", "b", "c"], "b", "b")).toEqual(["a", "b", "c"]);
  });

  it("sums up an account in one line for the picker", () => {
    useLang.setState({ lang: "en" });
    const t = (key: string, vars?: Record<string, string | number>) => `${key}${vars ? JSON.stringify(vars) : ""}`;
    const name = (x: LimitWindow | undefined) => (x?.kind === "weekly" ? "Weekly" : "5h");
    expect(accountLine(t, account("a"), name)).toBe('Pro · used{"percent":30,"window":"Weekly"}');
    expect(accountLine(t, account("a", { ready: false, blocked_until: 5 }), name)).toBe("Pro · limit");
    expect(accountLine(t, account("a", { usage: usage([], "signed_out") }), name)).toBe("signIn");
  });
});
