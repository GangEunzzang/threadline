import { create } from "zustand";

type State = {
  /** `project` edits that one; without it the dialog groups repositories into a new one, starting from `from`. */
  open: { project?: string; from?: string } | null;
  show: (what?: { project?: string; from?: string }) => void;
  close: () => void;
};

/** Grouping repositories is reachable from the sidebar, New feature, Settings and ⌘K, so its dialog sits above them all. */
export const useProjectDialog = create<State>((set) => ({
  open: null,
  show: (what = {}) => set({ open: what }),
  close: () => set({ open: null }),
}));
