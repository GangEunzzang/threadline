import type { RunScope } from "@threadline/api-client";
import { create } from "zustand";

export const PANEL_MIN = 320;
export const PANEL_MAX = 1100;

/** How tall the device stage is: a quick size, Fit (the panel's height), or a height dragged by hand. */
export type DeviceSize = "s" | "m" | "l" | "fit" | number;
export const QUICK_SIZES = { s: 360, m: 520, l: 720 } as const;
export const STAGE_MIN = 240;
export const STAGE_MAX = 1600;
const SIZE_KEY = "threadline.deviceSize";

export const clampStage = (h: number) => Math.round(Math.min(STAGE_MAX, Math.max(STAGE_MIN, h)));

/** The quick size a height matches, so its button shows as picked. */
export function quickSizeOf(size: DeviceSize): "s" | "m" | "l" | "fit" | null {
  if (typeof size === "string") return size;
  return (Object.keys(QUICK_SIZES) as (keyof typeof QUICK_SIZES)[]).find((k) => QUICK_SIZES[k] === size) ?? null;
}

export function readSizes(raw: string | null): Record<string, DeviceSize> {
  try {
    const parsed: unknown = JSON.parse(raw ?? "{}");
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const out: Record<string, DeviceSize> = {};
    for (const [repo, v] of Object.entries(parsed)) {
      if (v === "s" || v === "m" || v === "l" || v === "fit") out[repo] = v;
      else if (typeof v === "number" && Number.isFinite(v)) out[repo] = clampStage(v);
    }
    return out;
  } catch {
    return {};
  }
}

function loadSizes(): Record<string, DeviceSize> {
  try {
    return readSizes(localStorage.getItem(SIZE_KEY));
  } catch {
    return {};
  }
}

type ViewerState = {
  /** The map screen whose run is shown on the right, and which run (null = the newest). */
  screen: string | null;
  run: string | null;
  width: number;
  /** The panel moves to whatever runs next; off once the person picks Stay on this screen or an older run. */
  follow: boolean;
  /** The batch or run during which the person closed the panel, so it doesn't open again for it. */
  closedFor: string | null;
  /** The device size per repository, remembered across launches. */
  sizes: Record<string, DeviceSize>;
  /** The device fills the panel's height and the steps fold into a rail. */
  focus: boolean;
  /** The device is shown large over the whole window. */
  popped: boolean;
  open: (screen: string, run?: string | null, follow?: boolean) => void;
  close: (during?: string | null) => void;
  setFollow: (on: boolean) => void;
  setWidth: (w: number) => void;
  setSize: (repo: string, size: DeviceSize) => void;
  setFocus: (on: boolean) => void;
  setPopped: (on: boolean) => void;
};

export const clampWidth = (w: number) => Math.round(Math.min(PANEL_MAX, Math.max(PANEL_MIN, w)));

export const useRunViewer = create<ViewerState>((set) => ({
  screen: null,
  run: null,
  width: 420,
  follow: true,
  closedFor: null,
  sizes: loadSizes(),
  focus: false,
  popped: false,
  open: (screen, run = null, follow = run === null) => set({ screen, run, follow }),
  close: (during) => set((s) => ({ screen: null, run: null, popped: false, closedFor: during === undefined ? s.closedFor : during })),
  setFollow: (follow) => set({ follow }),
  setWidth: (w) => set({ width: clampWidth(w) }),
  setSize: (repo, size) =>
    set((s) => {
      const sizes = { ...s.sizes, [repo]: typeof size === "number" ? clampStage(size) : size };
      try {
        localStorage.setItem(SIZE_KEY, JSON.stringify(sizes));
      } catch {
        /* the size still applies for this session */
      }
      return { sizes };
    }),
  setFocus: (focus) => set({ focus }),
  setPopped: (popped) => set({ popped }),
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
