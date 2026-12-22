import { create } from "zustand";

type Picked = { byRepo: Record<string, string | undefined>; pick: (repo: string, set: string | undefined) => void };

/** The design set the Design system screens show, per repository; the repository's default until one is picked. */
export const usePickedSet = create<Picked>((set) => ({
  byRepo: {},
  pick: (repo, id) => set((s) => ({ byRepo: { ...s.byRepo, [repo]: id } })),
}));
