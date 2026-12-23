import { create } from "zustand";

/** A session to open on the Sessions screen, at message `n` when it came from a search hit. */
export type SessionTarget = { agent: string; id: string; n?: number };

export type SessionJump = { query: string; open?: SessionTarget };

/** What the Sessions screen should show when it opens next: set by ⌘K, taken once by the screen. */
export const useSessionJump = create<{ jump: SessionJump | null; at: number; set: (jump: SessionJump) => void; take: () => SessionJump | null }>((set, get) => ({
  jump: null,
  at: 0,
  set: (jump) => set((s) => ({ jump, at: s.at + 1 })),
  take: () => {
    const jump = get().jump;
    if (jump) set({ jump: null });
    return jump;
  },
}));
