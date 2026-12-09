import { create } from "zustand";

export const TERM_SIZES = [11, 12, 13, 14, 16] as const;
export type TermSize = (typeof TERM_SIZES)[number];
const KEY = "threadline.termFontSize";

function load(): TermSize {
  try {
    const n = Number(localStorage.getItem(KEY));
    return (TERM_SIZES as readonly number[]).includes(n) ? (n as TermSize) : 13;
  } catch {
    return 13;
  }
}

export const useTermFont = create<{ size: TermSize; setSize: (s: TermSize) => void }>((set) => ({
  size: load(),
  setSize: (size) => {
    try {
      localStorage.setItem(KEY, String(size));
    } catch {
      /* the size still applies for this session */
    }
    set({ size });
  },
}));
