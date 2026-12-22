import { create } from "zustand";

/** A pull request or issue address pasted into ⌘K, for New feature to pick up when it opens. */
export const usePendingLink = create<{ link: string | null; set: (link: string) => void; clear: () => void }>((set) => ({
  link: null,
  set: (link) => set({ link }),
  clear: () => set({ link: null }),
}));
