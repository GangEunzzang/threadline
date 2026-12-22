import { create } from "zustand";

/** `menuBar`: the menu bar item with the count of what waits on you. */
type Prefs = { enabled: boolean; sound: boolean; muted: string[]; menuBar: boolean };
const KEY = "threadline.notify";

function load(): Prefs {
  try {
    return { enabled: true, sound: false, muted: [], menuBar: true, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Prefs>) };
  } catch {
    return { enabled: true, sound: false, muted: [], menuBar: true };
  }
}

export const muteKey = (repo: string, id: string) => `${repo}#${id}`;

export const useNotifyPrefs = create<Prefs & { update: (p: Partial<Prefs>) => void; toggleMute: (key: string) => void }>((set, get) => ({
  ...load(),
  update: (p) => {
    const next = { enabled: get().enabled, sound: get().sound, muted: get().muted, menuBar: get().menuBar, ...p };
    localStorage.setItem(KEY, JSON.stringify(next));
    set(next);
  },
  toggleMute: (key) => {
    const muted = get().muted.includes(key) ? get().muted.filter((k) => k !== key) : [...get().muted, key];
    get().update({ muted });
  },
}));

export const PAUSE_MS = 60 * 60 * 1000;

/** Pings are paused by hand until a time, in the background service's prefs so every place that pings honours it. */
export function pausedNow(p: { paused_until_ms: number | null }, now = Date.now()): boolean {
  return p.paused_until_ms !== null && now < p.paused_until_ms;
}
