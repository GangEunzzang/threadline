import { create } from "zustand";

const KEY = "threadline.guide.v2";

export type GuideTab = "spec" | "design" | "changes" | "checks" | "ship";

type GuideState = {
  /** What the person last chose; null until they open or close it themselves. */
  choice: boolean | null;
  /** Open for someone with nothing yet: no feature anywhere and no repository with history. */
  auto: boolean;
  open: boolean;
  tab: { name: GuideTab; at: number } | null;
  setOpen: (open: boolean) => void;
  setAuto: (auto: boolean) => void;
  show: (tab: GuideTab) => void;
};

function saved(): boolean | null {
  const v = localStorage.getItem(KEY);
  return v === "open" ? true : v === "closed" ? false : null;
}

const initial = saved();

export const useGuide = create<GuideState>((set) => ({
  choice: initial,
  auto: false,
  open: initial ?? false,
  tab: null,
  setOpen: (open) => {
    localStorage.setItem(KEY, open ? "open" : "closed");
    set({ choice: open, open });
  },
  setAuto: (auto) => set((s) => (s.auto === auto ? s : { auto, open: s.choice ?? auto })),
  show: (name) => set({ tab: { name, at: Date.now() } }),
}));
