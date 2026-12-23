import { tr, useLang, type Dict } from "./i18n";

const text: Dict<"now" | "justNow" | "m" | "h" | "d" | "mAgo" | "hAgo" | "dAgo" | "under1s" | "s" | "ms"> = {
  en: { now: "now", justNow: "just now", m: "{n}m", h: "{n}h", d: "{n}d", mAgo: "{n}m ago", hAgo: "{n}h ago", dAgo: "{n}d ago", under1s: "under 1s", s: "{n}s", ms: "{m}m {s}s" },
  ko: { now: "방금", justNow: "방금", m: "{n}분", h: "{n}시간", d: "{n}일", mAgo: "{n}분 전", hAgo: "{n}시간 전", dAgo: "{n}일 전", under1s: "1초 미만", s: "{n}초", ms: "{m}분 {s}초" },
};

const locale = () => (useLang.getState().lang === "ko" ? "ko-KR" : "en-US");

/**
 * `compact` is for a fixed-width age cell ("3m", "Dec 8"); `sentence` goes inside a sentence ("3m ago", "Dec 8").
 * Korean reads the same in both ("3분 전", "12월 8일"): a bare "6일" reads as the 6th of the month.
 */
export type AgoVariant = "compact" | "sentence";

/** A calendar date in the app's language: "Dec 8", with the year when it is not this year, and the clock with `time`. */
export function absoluteDate(ms: number, { time = false, year, now = Date.now() }: { time?: boolean; year?: boolean; now?: number } = {}): string {
  const d = new Date(ms);
  const withYear = year ?? d.getFullYear() !== new Date(now).getFullYear();
  const date = d.toLocaleDateString(locale(), withYear ? { year: "numeric", month: "short", day: "numeric" } : { month: "short", day: "numeric" });
  return time ? `${date} ${clock(d)}` : date;
}

/** A month and its year: "December 2026". */
export function monthLabel(year: number, month: number): string {
  return new Date(year, month - 1, 1).toLocaleDateString(locale(), { year: "numeric", month: "long" });
}

/** A 24-hour clock time: "14:20". */
export function clock(d: Date | number): string {
  const at = typeof d === "number" ? new Date(d) : d;
  return `${String(at.getHours()).padStart(2, "0")}:${String(at.getMinutes()).padStart(2, "0")}`;
}

/** How long ago `ms` was. Within a week it is relative; after that it is the date, which never takes "ago". */
export function timeAgo(ms: number, variant: AgoVariant = "sentence", now = Date.now()): string {
  const t = tr(text);
  const bare = variant === "compact" && useLang.getState().lang !== "ko";
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return t(variant === "compact" ? "now" : "justNow");
  const m = Math.round(s / 60);
  if (m < 60) return t(bare ? "m" : "mAgo", { n: m });
  const h = Math.round(m / 60);
  if (h < 24) return t(bare ? "h" : "hAgo", { n: h });
  const d = Math.round(h / 24);
  if (d < 7) return t(bare ? "d" : "dAgo", { n: d });
  return absoluteDate(ms, { now });
}

/** The age for a fixed-width cell. Same as `timeAgo(ms, "compact")`. */
export function relativeTime(ms: number, now = Date.now()): string {
  return timeAgo(ms, "compact", now);
}

/** The age inside a sentence. Same as `timeAgo(ms, "sentence")`. */
export function ago(ms: number, now = Date.now()): string {
  return timeAgo(ms, "sentence", now);
}

/** A length of time since `from`, with no "ago": "3m", "5h", "6d". For "asleep for …". */
export function since(from: number, now = Date.now()): string {
  const t = tr(text);
  const m = Math.max(1, Math.round((now - from) / 60_000));
  if (m < 60) return t("m", { n: m });
  const h = Math.round(m / 60);
  if (h < 24) return t("h", { n: h });
  return t("d", { n: Math.round(h / 24) });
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
  ko: { d0: "일요일", d1: "월요일", d2: "화요일", d3: "수요일", d4: "목요일", d5: "금요일", d6: "토요일" },
};

/** A 24-hour clock time: "14:20" today, "Fri 09:00" within the week, "Dec 12 09:00" after that. */
export function resetTime(ms: number, now = Date.now()): string {
  const d = new Date(Math.round(ms / 60_000) * 60_000);
  if (d.toDateString() === new Date(now).toDateString()) return clock(d);
  if (ms - now < 6 * 24 * 60 * 60 * 1000) return `${tr(days)(`d${d.getDay()}` as "d0")} ${clock(d)}`;
  return absoluteDate(d.getTime(), { time: true, now });
}

/** Whether `ms` was less than `within` milliseconds ago. */
export function isRecent(ms: number, within = 60_000, now = Date.now()): boolean {
  return now - ms < within;
}
