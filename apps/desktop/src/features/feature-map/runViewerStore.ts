import { create } from "zustand";

export const PANEL_MIN = 320;
export const PANEL_MAX = 720;

type ViewerState = {
  /** The map screen whose run is shown on the right, and which run (null = the newest). */
  screen: string | null;
  run: string | null;
  width: number;
  open: (screen: string, run?: string | null) => void;
  close: () => void;
  setWidth: (w: number) => void;
};

export const clampWidth = (w: number) => Math.round(Math.min(PANEL_MAX, Math.max(PANEL_MIN, w)));

export const useRunViewer = create<ViewerState>((set) => ({
  screen: null,
  run: null,
  width: 420,
  open: (screen, run = null) => set({ screen, run }),
  close: () => set({ screen: null, run: null }),
  setWidth: (w) => set({ width: clampWidth(w) }),
}));
