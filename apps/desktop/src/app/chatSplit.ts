import { create } from "zustand";

export const CHAT_MIN = 360;
export const STAGE_MIN = 420;
export const SPLIT_STEP = 24;
const KEY = "threadline.chatWidth";

/** What fills the stage beside the chat: a step tab, or a tool panel opened from the header. */
export type StageView = "spec" | "design" | "changes" | "checks" | "ship" | "preview" | "browser" | "device" | "terminal" | "ports" | "files" | "cloud" | "runs" | "workers" | "session";

/** The chat's share of the body until the user drags: text-heavy steps give the chat more room, visual ones give the stage more. */
export function defaultRatio(view: StageView): number {
  if (view === "spec" || view === "checks") return 0.5;
  if (view === "design" || view === "preview" || view === "browser" || view === "device" || view === "ports") return 0.38;
  return 0.45;
}

/** The chat width that fits `body`: both sides keep their minimum, and when they can't, they share it. */
export function clampChat(width: number, body: number): number {
  if (body <= 0) return Math.max(0, Math.round(width));
  const most = body - STAGE_MIN;
  if (most < CHAT_MIN) return Math.round(body * 0.45);
  return Math.round(Math.min(most, Math.max(CHAT_MIN, width)));
}

/** The width to draw: the one the user dragged to, else the step's default, fitted to the body. */
export function chatWidth(body: number, stored: number | null, view: StageView): number {
  return clampChat(stored ?? body * defaultRatio(view), body);
}

export function readWidth(raw: string | null): number | null {
  if (raw === null || raw.trim() === "") return null;
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? Math.round(n) : null;
}

function load(): number | null {
  try {
    return readWidth(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

type SplitState = {
  width: number | null;
  focus: boolean;
  setWidth: (w: number | null) => void;
  setFocus: (on: boolean) => void;
};

export const useChatSplit = create<SplitState>((set) => ({
  width: load(),
  focus: false,
  setWidth: (width) => {
    try {
      if (width === null) localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, String(Math.round(width)));
    } catch {
      /* the width still applies for this session */
    }
    set({ width });
  },
  setFocus: (focus) => set({ focus }),
}));
