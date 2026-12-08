import { create } from "zustand";

const KEY = "threadline.guide";

export type GuideTab = "spec" | "design" | "changes" | "checks" | "ship";

type GuideState = {
  open: boolean;
  tab: { name: GuideTab; at: number } | null;
  setOpen: (open: boolean) => void;
  show: (tab: GuideTab) => void;
};

export const useGuide = create<GuideState>((set) => ({
  open: localStorage.getItem(KEY) !== "closed",
  tab: null,
  setOpen: (open) => {
    localStorage.setItem(KEY, open ? "open" : "closed");
    set({ open });
  },
  show: (name) => set({ tab: { name, at: Date.now() } }),
}));
