export type Lang = "en" | "ko";
export type Dict<K extends string> = { en: Record<K, string>; ko: Record<K, string> };
type Vars = Record<string, string | number>;

export const lang: Lang = typeof navigator !== "undefined" && navigator.language.toLowerCase().startsWith("ko") ? "ko" : "en";
if (typeof document !== "undefined") document.documentElement.lang = lang;

export type T<K extends string> = ((key: K, vars?: Vars) => string) & { plural: (n: number, one: K, other: K, vars?: Vars) => string };

function format(text: string, vars?: Vars): string {
  return vars ? text.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : text;
}

export function tr<K extends string>(dict: Dict<K>, l: Lang = lang): T<K> {
  const t = ((key: K, vars?: Vars) => format(dict[l][key] ?? dict.en[key], vars)) as T<K>;
  t.plural = (n, one, other, vars) => t(n === 1 && l === "en" ? one : other, { n, ...vars });
  return t;
}

export const useT = tr;

export function ago(ms: number, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  const ko = lang === "ko";
  if (s < 45) return ko ? "방금" : "just now";
  const m = Math.round(s / 60);
  if (m < 60) return ko ? `${m}분 전` : `${m}m ago`;
  const h = Math.round(m / 60);
  if (h < 24) return ko ? `${h}시간 전` : `${h}h ago`;
  const d = Math.round(h / 24);
  return ko ? `${d}일 전` : `${d}d ago`;
}

export function duration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return lang === "ko" ? `${s}초` : `${s}s`;
  const m = Math.floor(s / 60);
  return lang === "ko" ? `${m}분 ${s % 60}초` : `${m}m ${s % 60}s`;
}
