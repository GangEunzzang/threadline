import { create } from "zustand";

export const CHAT_MIN = 360;
export const CHAT_MAX = 640;
export const CHAT_DEFAULT = 400;
/** The stage is the wide side: the chat never takes it below this while the window allows. */
export const STAGE_MIN = 560;
export const SPLIT_STEP = 24;
const CHAT_FLOOR = 300;
const KEY = "threadline.chatWidth.v2";
const OLD_KEY = "threadline.chatWidth";

/** How narrow and how wide the chat may be in a body `body` px wide. In a body too small for both minimums the chat gives way first. */
export function chatBounds(body: number): { min: number; max: number } {
  if (body <= 0) return { min: CHAT_MIN, max: CHAT_MAX };
  const room = body - STAGE_MIN;
  if (room >= CHAT_MIN) return { min: CHAT_MIN, max: Math.min(CHAT_MAX, room) };
  const fixed = Math.max(CHAT_FLOOR, Math.min(CHAT_MIN, Math.round(body * 0.4)));
  return { min: fixed, max: fixed };
}

export function clampChat(width: number, body: number): number {
  const { min, max } = chatBounds(body);
  return Math.round(Math.min(max, Math.max(min, width)));
}

/** The chat width until the user drags: 400px, a little more on a wide window. */
export function defaultChat(body: number): number {
  return clampChat(Math.min(440, Math.max(CHAT_DEFAULT, body * 0.3)), body);
}

/** The width to draw: the one the user dragged to, else the default, fitted to the body. */
export function chatWidth(body: number, stored: number | null): number {
  return stored === null ? defaultChat(body) : clampChat(stored, body);
}

export function readWidth(raw: string | null): number | null {
  if (raw === null || raw.trim() === "") return null;
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? Math.round(n) : null;
}

/** A width saved before the chat had a maximum is kept only when it still fits; otherwise the default takes over. */
export function migrateWidth(current: string | null, old: string | null): number | null {
  const now = readWidth(current);
  if (now !== null) return Math.min(CHAT_MAX, Math.max(CHAT_FLOOR, now));
  const before = readWidth(old);
  return before !== null && before >= CHAT_MIN && before <= CHAT_MAX ? before : null;
}

function load(): number | null {
  try {
    const width = migrateWidth(localStorage.getItem(KEY), localStorage.getItem(OLD_KEY));
    if (localStorage.getItem(OLD_KEY) !== null) {
      localStorage.removeItem(OLD_KEY);
      if (width !== null) localStorage.setItem(KEY, String(width));
    }
    return width;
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
