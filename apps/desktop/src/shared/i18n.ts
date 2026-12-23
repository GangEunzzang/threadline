import { useMemo } from "react";
import { create } from "zustand";

export type Lang = "en" | "ko";
export type LangPref = "system" | Lang;
export type Dict<K extends string> = { en: Record<K, string>; ko: Record<K, string> };
type Vars = Record<string, string | number>;

const KEY = "threadline.lang";

function detect(): Lang {
  return navigator.language.toLowerCase().startsWith("ko") ? "ko" : "en";
}

function resolve(pref: LangPref): Lang {
  return pref === "system" ? detect() : pref;
}

const saved = (localStorage.getItem(KEY) as LangPref | null) ?? "system";

export const useLang = create<{ pref: LangPref; lang: Lang; setPref: (p: LangPref) => void }>((set) => ({
  pref: saved,
  lang: resolve(saved),
  setPref: (pref) => {
    localStorage.setItem(KEY, pref);
    const lang = resolve(pref);
    document.documentElement.lang = lang;
    set({ pref, lang });
  },
}));
document.documentElement.lang = resolve(saved);

/** `{name}` in the text is replaced by `vars.name`. */
export function format(text: string, vars?: Vars): string {
  return vars ? text.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : text;
}

function lookup<K extends string>(dict: Dict<K>, lang: Lang, key: K, vars?: Vars): string {
  return format(dict[lang][key] ?? dict.en[key], vars);
}

export type T<K extends string> = ((key: K, vars?: Vars) => string) & {
  /** English needs a singular and a plural; Korean uses the `other` form. */
  plural: (n: number, one: K, other: K, vars?: Vars) => string;
};

function make<K extends string>(dict: Dict<K>, lang: Lang): T<K> {
  const t = ((key: K, vars?: Vars) => lookup(dict, lang, key, vars)) as T<K>;
  t.plural = (n, one, other, vars) => lookup(dict, lang, n === 1 && lang === "en" ? one : other, { n, ...vars });
  return t;
}

/** In components: `const t = useT(text)` with a module-level `text` dictionary. */
export function useT<K extends string>(dict: Dict<K>): T<K> {
  const lang = useLang((s) => s.lang);
  return useMemo(() => make(dict, lang), [dict, lang]);
}

/** Outside components (helpers, stores): reads the current language once. */
export function tr<K extends string>(dict: Dict<K>): T<K> {
  return make(dict, useLang.getState().lang);
}
