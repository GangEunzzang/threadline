import { create } from "zustand";

/** A screen to open when the Map shows next, asked for from another screen. */
export const useMapFocus = create<{ screen: string | null; focus: (screen: string) => void; take: () => string | null }>((set, get) => ({
  screen: null,
  focus: (screen) => set({ screen }),
  take: () => {
    const screen = get().screen;
    if (screen) set({ screen: null });
    return screen;
  },
}));
