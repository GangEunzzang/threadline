import type { RunScope } from "@threadline/api-client";
import { create } from "zustand";

export const PANEL_MIN = 320;
export const PANEL_MAX = 720;

type ViewerState = {
  /** The map screen whose run is shown on the right, and which run (null = the newest). */
  screen: string | null;
  run: string | null;
  width: number;
  /** The panel moves to whatever runs next; off once the person picks Stay on this screen or an older run. */
  follow: boolean;
  /** The batch or run during which the person closed the panel, so it doesn't open again for it. */
  closedFor: string | null;
  open: (screen: string, run?: string | null, follow?: boolean) => void;
  close: (during?: string | null) => void;
  setFollow: (on: boolean) => void;
  setWidth: (w: number) => void;
};

export const clampWidth = (w: number) => Math.round(Math.min(PANEL_MAX, Math.max(PANEL_MIN, w)));

export const useRunViewer = create<ViewerState>((set) => ({
  screen: null,
  run: null,
  width: 420,
  follow: true,
  closedFor: null,
  open: (screen, run = null, follow = run === null) => set({ screen, run, follow }),
  close: (during) => set((s) => ({ screen: null, run: null, closedFor: during === undefined ? s.closedFor : during })),
  setFollow: (follow) => set({ follow }),
  setWidth: (w) => set({ width: clampWidth(w) }),
}));

/** Run all asked for from ⌘K, picked up by the Map screen so its progress and errors show there. */
export const useRunAllRequest = create<{ scope: RunScope | null; request: (s: RunScope) => void; take: () => RunScope | null }>((set, get) => ({
  scope: null,
  request: (scope) => set({ scope }),
  take: () => {
    const s = get().scope;
    set({ scope: null });
    return s;
  },
}));
