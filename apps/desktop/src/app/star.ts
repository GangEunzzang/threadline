import type { Finished } from "@threadline/api-client";
import { create } from "zustand";

const KEY = "threadline.star";
const FIRST_AT = 3;
const REST_MS = 14 * 24 * 60 * 60 * 1000;

export const STAR_URL = "https://github.com/GangEunzzang/threadline";

/** `done`: starred or sent to GitHub, never asked again. Otherwise quiet until `until` and `nextAt` finished pieces of work. */
export type StarAsk = { done: boolean; nextAt: number; until: number };

export const FRESH: StarAsk = { done: false, nextAt: FIRST_AT, until: 0 };

const COUNTED: Finished["kind"][] = ["build", "pr_opened", "merged"];

export function goodWork(items: Finished[]): number {
  return items.filter((i) => i.ok && COUNTED.includes(i.kind)).length;
}

export function due(ask: StarAsk, finished: number, now: number): boolean {
  return !ask.done && finished >= ask.nextAt && now >= ask.until;
}

export function later(finished: number, now: number): StarAsk {
  return { done: false, nextAt: Math.max(FIRST_AT, finished) * 2, until: now + REST_MS };
}

function load(): StarAsk {
  try {
    return { ...FRESH, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<StarAsk>) };
  } catch {
    return FRESH;
  }
}

type StarState = {
  ask: StarAsk;
  /** Opened from the menu, or kept open to say thanks. */
  open: boolean;
  setOpen: (open: boolean) => void;
  setAsk: (ask: StarAsk) => void;
};

export const useStar = create<StarState>((set) => ({
  ask: load(),
  open: false,
  setOpen: (open) => set({ open }),
  setAsk: (ask) => {
    localStorage.setItem(KEY, JSON.stringify(ask));
    set({ ask });
  },
}));
