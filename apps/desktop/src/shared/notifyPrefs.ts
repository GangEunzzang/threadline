import { create } from "zustand";

type Prefs = { enabled: boolean; sound: boolean; muted: string[] };
const KEY = "threadline.notify";

function load(): Prefs {
  try {
    return { enabled: true, sound: false, muted: [], ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Prefs>) };
  } catch {
    return { enabled: true, sound: false, muted: [] };
  }
}

export const muteKey = (repo: string, id: string) => `${repo}#${id}`;

export const useNotifyPrefs = create<Prefs & { update: (p: Partial<Prefs>) => void; toggleMute: (key: string) => void }>((set, get) => ({
  ...load(),
  update: (p) => {
    const next = { enabled: get().enabled, sound: get().sound, muted: get().muted, ...p };
    localStorage.setItem(KEY, JSON.stringify(next));
    set(next);
  },
  toggleMute: (key) => {
    const muted = get().muted.includes(key) ? get().muted.filter((k) => k !== key) : [...get().muted, key];
    get().update({ muted });
  },
}));
