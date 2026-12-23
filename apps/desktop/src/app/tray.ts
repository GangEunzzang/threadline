import type { FeatureView, LiveSession, PingPrefs, RepoInfo, TermAgentStatus } from "@threadline/api-client";
import { matches, rankNeeds, rowsOf, type WorkRow } from "../features/work";
import { agentName } from "../shared/agentName";
import { tr, type Dict } from "../shared/i18n";
import { muteKey, pausedNow } from "../shared/notifyPrefs";
import { resetTime } from "../shared/time";
import { quietNow, termAgentMessage } from "./notify";

export type TrayAction = "pause" | "resume";

export type TrayEntry =
  | { kind: "separator" }
  | { kind: "info"; label: string }
  | { kind: "link"; label: string; url: string }
  | { kind: "action"; label: string; id: TrayAction }
  | { kind: "open"; label: string }
  | { kind: "quit"; label: string };

/** What the app shell turns into the menu bar item. `idle` is the menu it falls back to when the window stops updating it. */
export type TrayModel = {
  show: boolean;
  title: string;
  tooltip: string;
  counts: { waiting: number; running: number; failed: number };
  held: "paused" | "quiet" | null;
  entries: TrayEntry[];
  idle: TrayEntry[];
};

export type TrayInput = {
  show: boolean;
  connected: boolean;
  loads: { repo: RepoInfo; data: FeatureView[] | undefined; pending: boolean }[];
  terminals: TermAgentStatus[] | undefined;
  outside: LiveSession[] | undefined;
  muted: string[];
  pings: Pick<PingPrefs, "quiet" | "paused_until_ms"> | undefined;
  now: Date;
};

export const TOP = 5;
const TITLE_MAX = 40;
const NEED_MAX = 64;

const text: Dict<
  | "waiting" | "running" | "failed" | "nothing" | "checking" | "connecting" | "paused" | "quiet" | "more" | "newFeature" | "open" | "quit"
  | "pause" | "resume" | "stale" | "outsideWaiting" | "tip" | "tipNone"
> = {
  en: {
    waiting: "{n} waiting on you",
    running: "{n} running",
    failed: "{n} failed",
    nothing: "Nothing is waiting on you",
    checking: "Checking your repositories…",
    connecting: "Connecting to the background service…",
    paused: "Notifications paused until {time}",
    quiet: "Quiet hours until {time}",
    more: "{n} more in the Brief…",
    newFeature: "New feature…",
    open: "Open Threadline",
    quit: "Quit Threadline",
    pause: "Pause notifications for 1 hour",
    resume: "Resume notifications",
    stale: "Not updating. Open Threadline to refresh.",
    outsideWaiting: "{agent} is waiting outside Threadline",
    tip: "Threadline · {n} waiting on you",
    tipNone: "Threadline",
  },
  ko: {
    waiting: "{n}개가 나를 기다려요",
    running: "{n}개 실행 중",
    failed: "{n}개 실패",
    nothing: "나를 기다리는 일이 없어요",
    checking: "저장소를 확인하고 있어요…",
    connecting: "백그라운드 서비스에 연결하고 있어요…",
    paused: "{time}까지 알림 일시 중지",
    quiet: "{time}까지 방해 금지 시간",
    more: "브리핑에서 {n}개 더 보기…",
    newFeature: "새 기능…",
    open: "Threadline 열기",
    quit: "Threadline 종료",
    pause: "1시간 동안 알림 일시 중지",
    resume: "알림 다시 받기",
    stale: "업데이트가 멈췄어요. Threadline을 열면 새로 고쳐요.",
    outsideWaiting: "{agent}이(가) Threadline 밖에서 나를 기다려요",
    tip: "Threadline · {n}개가 나를 기다려요",
    tipNone: "Threadline",
  },
};

export function clip(s: string, max: number): string {
  const flat = s.replace(/\s+/g, " ").trim();
  return flat.length > max ? `${flat.slice(0, max - 1).trimEnd()}…` : flat;
}

const featureUrl = (repo: string, id: string) => `threadline://open?repo=${encodeURIComponent(repo)}&feature=${encodeURIComponent(id)}`;
const threadUrl = (repo: string, thread: string) => `threadline://open?repo=${encodeURIComponent(repo)}&thread=${encodeURIComponent(thread)}`;
const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const baseName = (path: string) => path.split("/").filter(Boolean).pop() ?? path;

function rowEntry(r: WorkRow): TrayEntry {
  const need = r.need?.text ?? (r.term ? termAgentMessage(r.term) : null) ?? "";
  const head = `${r.repo.name} · ${r.f.id} · ${clip(r.f.title, TITLE_MAX)}`;
  return { kind: "link", label: need ? `${head} — ${clip(need, NEED_MAX)}` : head, url: featureUrl(r.repo.path, r.f.id) };
}

/**
 * The menu bar item, from what All work, the Brief and the Dock badge already read.
 * The menu counts everything; the number by the icon leaves out muted features and hides while pings are paused or in quiet hours.
 */
export function trayModel(input: TrayInput): TrayModel {
  const t = tr(text);
  const idle: TrayEntry[] = [{ kind: "info", label: t("stale") }, { kind: "separator" }, { kind: "open", label: t("open") }, { kind: "quit", label: t("quit") }];
  const none = { waiting: 0, running: 0, failed: 0 };
  if (!input.show) return { show: false, title: "", tooltip: "", counts: none, held: null, entries: [], idle: [] };
  const foot: TrayEntry[] = [{ kind: "open", label: t("open") }, { kind: "separator" }, { kind: "quit", label: t("quit") }];
  if (!input.connected) return { show: true, title: "", tooltip: t("tipNone"), counts: none, held: null, entries: [{ kind: "info", label: t("connecting") }, { kind: "separator" }, ...foot], idle };

  const rows = input.loads.flatMap((l) => (l.data ? rowsOf(l.repo, l.data, input.terminals) : [])).filter((r) => r.f.group !== "shipped");
  const waiting = rankNeeds(rows.filter((r) => r.need && r.need.kind !== "failed"));
  const failed = rows.filter((r) => r.need?.kind === "failed" || (!r.need && r.term?.state === "error"));
  const running = rows.filter((r) => matches(r, "running"));
  const outside = input.outside ?? [];
  const outWaiting = outside.filter((s) => s.state === "waiting");
  const counts = { waiting: waiting.length + outWaiting.length, running: running.length + outside.filter((s) => s.state === "working").length, failed: failed.length };

  const loud = (r: WorkRow) => !input.muted.includes(muteKey(r.repo.path, r.f.id));
  const nudge = waiting.filter(loud).length + failed.filter(loud).length + outWaiting.length;
  const pings = input.pings;
  const held = pings && pausedNow(pings, input.now.getTime()) ? "paused" : pings && quietNow(pings, input.now) ? "quiet" : null;
  const title = held || nudge === 0 ? "" : nudge > 99 ? "99+" : String(nudge);

  const parts = [counts.waiting > 0 && t("waiting", { n: counts.waiting }), counts.running > 0 && t("running", { n: counts.running }), counts.failed > 0 && t("failed", { n: counts.failed })].filter(Boolean);
  const settled = input.loads.every((l) => !l.pending);
  const summary = counts.waiting === 0 ? [t(settled ? "nothing" : "checking"), ...parts].join(" · ") : parts.join(" · ");
  const entries: TrayEntry[] = [{ kind: "info", label: summary }];
  if (held === "paused" && pings?.paused_until_ms != null) entries.push({ kind: "info", label: t("paused", { time: resetTime(pings.paused_until_ms, input.now.getTime()) }) });
  if (held === "quiet" && pings?.quiet) entries.push({ kind: "info", label: t("quiet", { time: hhmm(pings.quiet.to) }) });

  const repoName = (path: string) => input.loads.find((l) => l.repo.path === path)?.repo.name ?? baseName(path);
  const items: TrayEntry[] = [
    ...waiting.map(rowEntry),
    ...outWaiting.map((s): TrayEntry => {
      const agent = agentName(s.agent);
      return { kind: "link", label: `${repoName(s.repo)} · ${clip(s.title || agent, TITLE_MAX)} — ${clip(s.detail ?? t("outsideWaiting", { agent }), NEED_MAX)}`, url: threadUrl(s.repo, s.thread) };
    }),
    ...failed.map(rowEntry),
  ];
  if (items.length > 0) entries.push({ kind: "separator" }, ...items.slice(0, TOP));
  if (items.length > TOP) entries.push({ kind: "link", label: t("more", { n: items.length - TOP }), url: "threadline://brief" });
  entries.push({ kind: "separator" });
  if (input.loads.length > 0) entries.push({ kind: "link", label: t("newFeature"), url: "threadline://new" });
  entries.push({ kind: "open", label: t("open") }, { kind: "separator" });
  if (pings) entries.push(held === "paused" ? { kind: "action", label: t("resume"), id: "resume" } : { kind: "action", label: t("pause"), id: "pause" }, { kind: "separator" });
  entries.push({ kind: "quit", label: t("quit") });

  return { show: true, title, tooltip: nudge > 0 && !held ? t("tip", { n: nudge }) : t("tipNone"), counts, held, entries, idle };
}

/** The menu as plain text, one entry a line, for docs and tests. */
export function trayText(model: TrayModel): string {
  return model.entries.map((e) => (e.kind === "separator" ? "---" : e.label)).join("\n");
}
