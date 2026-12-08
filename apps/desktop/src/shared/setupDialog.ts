import { create } from "zustand";

type State = { open: boolean; skipped: string[]; setOpen: (open: boolean) => void; skip: (repo: string) => void };

/** Setup opens by itself for an unconfigured repository until it's closed once in this session. */
export const useSetupDialog = create<State>((set) => ({
  open: false,
  skipped: [],
  setOpen: (open) => set({ open }),
  skip: (repo) => set((s) => ({ open: false, skipped: s.skipped.includes(repo) ? s.skipped : [...s.skipped, repo] })),
}));
