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

const GPU_KEY = "threadline.termGpu";

function loadGpu(): boolean {
  try {
    return localStorage.getItem(GPU_KEY) !== "off";
  } catch {
    return true;
  }
}

/** Whether terminals draw with the GPU; a pane falls back by itself when the GPU isn't there or its context is lost. */
export const useTermGpu = create<{ gpu: boolean; setGpu: (on: boolean) => void }>((set) => ({
  gpu: loadGpu(),
  setGpu: (gpu) => {
    try {
      localStorage.setItem(GPU_KEY, gpu ? "on" : "off");
    } catch {
      /* the choice still applies for this session */
    }
    set({ gpu });
  },
}));
