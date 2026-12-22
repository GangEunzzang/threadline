import { useCallback } from "react";
import { create } from "zustand";

type State = { on: Record<string, boolean>; set: (feature: string, on: boolean) => void; toggle: (feature: string) => void };

/** Whether Annotate is on for a feature; shared by its Preview and Browser panes and the shortcut. */
export const useAnnotate = create<State>((set) => ({
  on: {},
  set: (feature, on) => set((s) => ({ on: { ...s.on, [feature]: on } })),
  toggle: (feature) => set((s) => ({ on: { ...s.on, [feature]: !s.on[feature] } })),
}));

export function useAnnotating(feature: string): [boolean, (on: boolean) => void] {
  const on = useAnnotate((s) => !!s.on[feature]);
  const set = useAnnotate((s) => s.set);
  return [on, useCallback((v: boolean) => set(feature, v), [set, feature])];
}
