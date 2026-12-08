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

export function ago(ms: number, now = Date.now()): string {
  const t = tr(text);
  const r = relativeTime(ms, now);
  if (r === t("now")) return t("justNow");
  return /^\d/.test(r) ? t("ago", { r }) : r;
}
