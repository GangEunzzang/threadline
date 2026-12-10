import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";
import type { CustomTheme } from "./themeImport";

export type Builtin = "system" | "light" | "dark" | "solarized-light" | "solarized-dark" | "contrast";
/** A built-in theme, or `custom:<id>` for an imported one. */
export type Theme = Builtin | `custom:${string}`;

export const BUILTINS: { id: Builtin; base: "light" | "dark" | null }[] = [
  { id: "system", base: null },
  { id: "light", base: "light" },
  { id: "dark", base: "dark" },
  { id: "solarized-light", base: "light" },
  { id: "solarized-dark", base: "dark" },
  { id: "contrast", base: "dark" },
];

const KEY = "threadline.theme";
const CUSTOM_KEY = "threadline.themes";

function loadCustom(): CustomTheme[] {
  try {
    return JSON.parse(localStorage.getItem(CUSTOM_KEY) ?? "[]") as CustomTheme[];
  } catch {
    return [];
  }
}

let painted: string[] = [];

/** Sets the tokens an imported theme overrides; `null` clears them. */
export function paint(tokens: Record<string, string> | null) {
  const root = document.documentElement;
  for (const name of painted) root.style.removeProperty(name);
  painted = tokens ? Object.keys(tokens) : [];
  for (const [name, value] of Object.entries(tokens ?? {})) root.style.setProperty(name, value);
}

function apply(theme: Theme, custom: CustomTheme[]) {
  const imported = theme.startsWith("custom:") ? custom.find((c) => `custom:${c.id}` === theme) : undefined;
  const id = imported ? imported.base : theme === "system" || theme.startsWith("custom:") ? null : theme;
  if (id) document.documentElement.dataset.theme = id;
  else delete document.documentElement.dataset.theme;
  paint(imported?.tokens ?? null);
  const base = imported?.base ?? BUILTINS.find((b) => b.id === theme)?.base ?? null;
  void getCurrentWindow()
    .setTheme(base)
    .catch(() => undefined);
}

const savedCustom = loadCustom();
const stored = (localStorage.getItem(KEY) as Theme | null) ?? "system";
const saved: Theme = stored.startsWith("custom:") && !savedCustom.some((c) => `custom:${c.id}` === stored) ? "system" : stored;
apply(saved, savedCustom);

type ThemeState = {
  theme: Theme;
  custom: CustomTheme[];
  setTheme: (t: Theme) => void;
  addCustom: (t: CustomTheme) => void;
  removeCustom: (id: string) => void;
  /** Shows a theme without saving it, for the import preview; `null` goes back to the saved one. */
  preview: (t: CustomTheme | null) => void;
};

export const useTheme = create<ThemeState>((set, get) => ({
  theme: saved,
  custom: savedCustom,
  setTheme: (theme) => {
    localStorage.setItem(KEY, theme);
    apply(theme, get().custom);
    set({ theme });
  },
  addCustom: (t) => {
    const custom = [...get().custom.filter((c) => c.id !== t.id), t];
    localStorage.setItem(CUSTOM_KEY, JSON.stringify(custom));
    set({ custom });
    get().setTheme(`custom:${t.id}`);
  },
  removeCustom: (id) => {
    const custom = get().custom.filter((c) => c.id !== id);
    localStorage.setItem(CUSTOM_KEY, JSON.stringify(custom));
    set({ custom });
    if (get().theme === `custom:${id}`) get().setTheme("system");
  },
  preview: (t) => {
    if (!t) return apply(get().theme, get().custom);
    apply(`custom:${t.id}`, [t, ...get().custom]);
  },
}));
