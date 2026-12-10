import { create } from "zustand";

export type MapLayout = "grid" | "list";
const KEY = "threadline.mapLayout";

function load(): MapLayout {
  try {
    return localStorage.getItem(KEY) === "list" ? "list" : "grid";
  } catch {
    return "grid";
  }
}

export const useMapLayout = create<{ layout: MapLayout; setLayout: (l: MapLayout) => void }>((set) => ({
  layout: load(),
  setLayout: (layout) => {
    try {
      localStorage.setItem(KEY, layout);
    } catch {
      /* the choice still applies for this session */
    }
    set({ layout });
  },
}));
