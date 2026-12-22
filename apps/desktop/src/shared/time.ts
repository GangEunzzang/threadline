import { tr, type Dict } from "./i18n";

const text: Dict<"now" | "m" | "h" | "d" | "under1s" | "s" | "ms" | "justNow" | "ago"> = {
  en: { now: "now", m: "{n}m", h: "{n}h", d: "{n}d", under1s: "under 1s", s: "{n}s", ms: "{m}m {s}s", justNow: "just now", ago: "{r} ago" },
  ko: { now: "방금", m: "{n}분", h: "{n}시간", d: "{n}일", under1s: "1초 미만", s: "{n}초", ms: "{m}분 {s}초", justNow: "방금", ago: "{r} 전" },
};

export function relativeTime(ms: number, now = Date.now()): string {
  const t = tr(text);
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return t("now");
  const m = Math.round(s / 60);
  if (m < 60) return t("m", { n: m });
  const h = Math.round(m / 60);
  if (h < 24) return t("h", { n: h });
  const d = Math.round(h / 24);
  if (d < 7) return t("d", { n: d });
  return new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function duration(ms: number): string {
  const t = tr(text);
  if (ms < 1000) return t("under1s");
  const s = Math.round(ms / 1000);
  if (s < 60) return t("s", { n: s });
  return t("ms", { m: Math.floor(s / 60), s: s % 60 });
}

const days: Dict<"d0" | "d1" | "d2" | "d3" | "d4" | "d5" | "d6"> = {
  en: { d0: "Sun", d1: "Mon", d2: "Tue", d3: "Wed", d4: "Thu", d5: "Fri", d6: "Sat" },
  ko: { d0: "일", d1: "월", d2: "화", d3: "수", d4: "목", d5: "금", d6: "토" },
};

/** A 24-hour clock time: "14:20" today, "Fri 09:00" within the week, "Dec 12 09:00" after that. */
export function resetTime(ms: number, now = Date.now()): string {
  const d = new Date(Math.round(ms / 60_000) * 60_000);
  const clock = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  if (d.toDateString() === new Date(now).toDateString()) return clock;
  if (ms - now < 6 * 24 * 60 * 60 * 1000) return `${tr(days)(`d${d.getDay()}` as "d0")} ${clock}`;
  return `${d.toLocaleDateString(undefined, { month: "short", day: "numeric" })} ${clock}`;
}

export function ago(ms: number, now = Date.now()): string {
  const t = tr(text);
  const r = relativeTime(ms, now);
  if (r === t("now")) return t("justNow");
  return /^\d/.test(r) ? t("ago", { r }) : r;
}

/** Whether `ms` was less than `within` milliseconds ago. */
export function isRecent(ms: number, within = 60_000, now = Date.now()): boolean {
  return now - ms < within;
}
