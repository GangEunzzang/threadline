import type { FeatureView, LiveSession, RepoInfo, StageView, TermAgentStatus } from "@threadline/api-client";
import { beforeEach, describe, expect, it } from "vitest";
import { useLang } from "../shared/i18n";
import { clip, TOP, trayModel, trayText, type TrayInput } from "./tray";

const shop: RepoInfo = { path: "/r/acme shop", name: "acme-shop", branch: "main" };
const pocket: RepoInfo = { path: "/r/pocket", name: "pocket", branch: "main" };

function stages(over: Partial<Record<StageView["id"], StageView["status"]>>): StageView[] {
  return (["spec", "design", "build", "qa", "ship"] as const).map((id) => ({ id, status: over[id] ?? "waiting", note: "", say: { code: "", vars: {} } }) as unknown as StageView);
}

function feature(id: string, over: Partial<FeatureView> = {}, stage: Partial<Record<StageView["id"], StageView["status"]>> = { spec: "done", build: "active" }): FeatureView {
  return { id, title: id, stages: stages(stage), group: "in_progress", last_run: null, checks: null, shipped: null, waiting_for: null, asked: null, paused: null, design: null, build_started: true, updated_ms: 0, questions: [], spec: "## What\n- A thing", reviewing: false, parent: null, workers: [], ...over } as unknown as FeatureView;
}

const asked = (id: string, title: string, question: string) => feature(id, { title, asked: { kind: "question", text: question } as FeatureView["asked"] });
const ready = (id: string, title: string) => feature(id, { title }, { spec: "done", build: "done", qa: "done", ship: "needs_you" });
const spec = (id: string, title: string) => feature(id, { title }, { spec: "needs_you" });
const broke = (id: string, title: string) => feature(id, { title }, { spec: "done", build: "failed" });
const busy = (id: string, title: string) => feature(id, { title, last_run: { running: true, branch: "b", agent: "claude" } as FeatureView["last_run"] });
const term = (repo: string, id: string, state: TermAgentStatus["state"]): TermAgentStatus => ({ pane: `${id}-${state}`, repo, feature: id, agent: "claude", state, detail: null, at_ms: 1 }) as unknown as TermAgentStatus;
const live = (state: LiveSession["state"], over: Partial<LiveSession> = {}): LiveSession => ({ repo: shop.path, session: `s-${state}`, agent: "codex", state, title: "Tidy the importer", detail: null, branch: "feat/importer", thread: "issue:ABC-123", at_ms: 1, ...over });

const at = (h: number, m = 0) => new Date(2026, 0, 5, h, m);

function input(over: Partial<TrayInput> = {}): TrayInput {
  return { show: true, connected: true, loads: [], terminals: [], outside: [], muted: [], pings: { quiet: null, paused_until_ms: null }, now: at(12), ...over };
}

const rich = (): TrayInput["loads"] => [
  { repo: shop, pending: false, data: [spec("FEAT-1", "Gift cards"), asked("FEAT-2", "Bulk export of orders", "Should the export include refunds?"), broke("FEAT-3", "Wishlist"), busy("FEAT-4", "Faster search"), feature("FEAT-5", { title: "Old", group: "shipped" })] },
  { repo: pocket, pending: false, data: [ready("FEAT-1", "Savings goal on Home"), busy("FEAT-2", "Budget chart")] },
];

describe("menu bar item", () => {
  beforeEach(() => useLang.getState().setPref("en"));

  it("counts every repository and lists what waits on you in the Brief's order", () => {
    const m = trayModel(input({ loads: rich() }));
    expect(m.counts).toEqual({ waiting: 3, running: 2, failed: 1 });
    expect(m.title).toBe("4");
    expect(m.tooltip).toBe("Threadline · 4 waiting on you");
    expect(trayText(m)).toBe(
      [
        "3 waiting on you · 2 running · 1 failed",
        "---",
        "acme-shop · FEAT-2 · Bulk export of orders — The agent asked: Should the export include refunds?",
        "pocket · FEAT-1 · Savings goal on Home — Ready to ship",
        "acme-shop · FEAT-1 · Gift cards — Spec waiting for your approval",
        "acme-shop · FEAT-3 · Wishlist — The agent’s last run failed",
        "---",
        "New feature…",
        "Open Threadline",
        "---",
        "Pause notifications for 1 hour",
        "---",
        "Quit Threadline",
      ].join("\n"),
    );
    const first = m.entries[2];
    expect(first).toMatchObject({ kind: "link", url: "threadline://open?repo=%2Fr%2Facme%20shop&feature=FEAT-2" });
  });

  it("counts agents in Threadline's terminals and sessions outside it", () => {
    const loads: TrayInput["loads"] = [{ repo: shop, pending: false, data: [feature("FEAT-1", { title: "Coupons" }), feature("FEAT-2", { title: "Search" }), feature("FEAT-3", { title: "Cart" })] }];
    const terminals = [term(shop.path, "FEAT-1", "waiting"), term(shop.path, "FEAT-2", "working"), term(shop.path, "FEAT-3", "error")];
    const m = trayModel(input({ loads, terminals, outside: [live("waiting"), live("working")] }));
    expect(m.counts).toEqual({ waiting: 2, running: 2, failed: 1 });
    expect(m.title).toBe("3");
    const labels = trayText(m).split("\n");
    expect(labels[2]).toBe("acme-shop · FEAT-1 · Coupons — Claude Code is waiting for you in the terminal");
    expect(labels[3]).toBe("acme-shop · Tidy the importer — Codex is waiting outside Threadline");
    expect(labels[4]).toBe("acme-shop · FEAT-3 · Cart — Claude Code stopped with an error in the terminal.");
    expect(m.entries[3]).toMatchObject({ url: "threadline://open?repo=%2Fr%2Facme%20shop&thread=issue%3AABC-123" });
  });

  it("keeps the top few and sends the rest to the Brief, with long titles cut", () => {
    const long = "Let customers export every order of the last five years as one spreadsheet";
    const data = [asked("FEAT-1", long, "A very long question ".repeat(8)), ...[2, 3, 4, 5, 6, 7, 8].map((n) => spec(`FEAT-${n}`, `Feature ${n}`))];
    const m = trayModel(input({ loads: [{ repo: shop, pending: false, data }] }));
    const links = m.entries.filter((e) => e.kind === "link");
    expect(links).toHaveLength(TOP + 2);
    expect(links[0]?.label).toBe("acme-shop · FEAT-1 · Let customers export every order of the… — The agent asked: A very long question A very long question A ve…");
    expect(links[TOP]).toEqual({ kind: "link", label: "3 more in the Brief…", url: "threadline://brief" });
    expect(clip("a  b\n c", 10)).toBe("a b c");
    expect(clip("abcdefghij", 5)).toBe("abcd…");
  });

  it("leaves muted features out of the number by the icon, not out of the menu", () => {
    const m = trayModel(input({ loads: rich(), muted: ["/r/acme shop#FEAT-2", "/r/acme shop#FEAT-3"] }));
    expect(m.title).toBe("2");
    expect(m.counts).toEqual({ waiting: 3, running: 2, failed: 1 });
    const all = trayModel(input({ loads: rich(), muted: ["/r/acme shop#FEAT-1", "/r/acme shop#FEAT-2", "/r/acme shop#FEAT-3", "/r/pocket#FEAT-1"] }));
    expect([all.title, all.tooltip]).toEqual(["", "Threadline"]);
  });

  it("hides the number while notifications are paused and offers to resume", () => {
    const m = trayModel(input({ loads: rich(), pings: { quiet: null, paused_until_ms: at(12, 40).getTime() } }));
    expect([m.title, m.held]).toEqual(["", "paused"]);
    const labels = trayText(m).split("\n");
    expect(labels.slice(0, 2)).toEqual(["3 waiting on you · 2 running · 1 failed", "Notifications paused until 12:40"]);
    expect(m.entries).toContainEqual({ kind: "action", label: "Resume notifications", id: "resume" });
    const later = trayModel(input({ loads: rich(), now: at(12, 40), pings: { quiet: null, paused_until_ms: at(12, 40).getTime() } }));
    expect([later.title, later.held]).toEqual(["4", null]);
    expect(later.entries).toContainEqual({ kind: "action", label: "Pause notifications for 1 hour", id: "pause" });
  });

  it("hides the number during quiet hours", () => {
    const night = { quiet: { from: 22 * 60, to: 8 * 60 }, paused_until_ms: null };
    const m = trayModel(input({ loads: rich(), pings: night, now: at(23) }));
    expect([m.title, m.held]).toEqual(["", "quiet"]);
    expect(trayText(m).split("\n")[1]).toBe("Quiet hours until 08:00");
    expect(trayModel(input({ loads: rich(), pings: night, now: at(9) })).title).toBe("4");
  });

  it("shows nothing when it is turned off", () => {
    expect(trayModel(input({ show: false, loads: rich() }))).toEqual({ show: false, title: "", tooltip: "", counts: { waiting: 0, running: 0, failed: 0 }, held: null, entries: [], idle: [] });
  });

  it("says so when nothing waits, while repositories load and before the service answers", () => {
    const calm = trayModel(input({ loads: [{ repo: pocket, pending: false, data: [] }] }));
    expect(calm.title).toBe("");
    expect(trayText(calm)).toBe(["Nothing is waiting on you", "---", "New feature…", "Open Threadline", "---", "Pause notifications for 1 hour", "---", "Quit Threadline"].join("\n"));
    expect(trayText(trayModel(input({ loads: [{ repo: pocket, pending: false, data: [busy("FEAT-1", "Chart")] }] }))).split("\n")[0]).toBe("Nothing is waiting on you · 1 running");
    expect(trayText(trayModel(input({ loads: [{ repo: pocket, pending: true, data: undefined }] }))).split("\n")[0]).toBe("Checking your repositories…");
    expect(trayText(trayModel(input()))).toBe(["Nothing is waiting on you", "---", "Open Threadline", "---", "Pause notifications for 1 hour", "---", "Quit Threadline"].join("\n"));
    const off = trayModel(input({ connected: false, loads: rich() }));
    expect([off.title, trayText(off)]).toEqual(["", ["Connecting to the background service…", "---", "Open Threadline", "---", "Quit Threadline"].join("\n")]);
    expect(off.idle.map((e) => e.kind)).toEqual(["info", "separator", "open", "quit"]);
  });

  it("speaks Korean", () => {
    useLang.getState().setPref("ko");
    const m = trayModel(input({ loads: rich(), pings: { quiet: null, paused_until_ms: at(12, 40).getTime() } }));
    const labels = trayText(m).split("\n");
    expect(labels[0]).toBe("3개가 나를 기다려요 · 2개 실행 중 · 1개 실패");
    expect(labels[1]).toBe("12:40까지 알림 일시 중지");
    expect(labels.slice(-6)).toEqual(["새 기능…", "Threadline 열기", "---", "알림 다시 받기", "---", "Threadline 종료"]);
    expect(m.idle[0]).toEqual({ kind: "info", label: "업데이트가 멈췄어요. Threadline을 열면 새로 고쳐요." });
  });
});
