import { create } from "zustand";

export type RewindMode = "chat" | "both" | "files";

export type SessionPanel = { kind: "rewind"; seq: number; text: string; mode: RewindMode } | { kind: "helpers"; task: string | null };

type State = {
  byFeature: Record<string, SessionPanel | undefined>;
  /** Text to put back in the composer after the chat went back to before it. */
  refill: Record<string, string | undefined>;
  open: (feature: string, panel: SessionPanel) => void;
  close: (feature: string) => void;
  setRefill: (feature: string, text: string | undefined) => void;
};

export const useSessionPanel = create<State>((set) => ({
  byFeature: {},
  refill: {},
  open: (feature, panel) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: panel } })),
  close: (feature) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: undefined } })),
  setRefill: (feature, text) => set((s) => ({ refill: { ...s.refill, [feature]: text } })),
}));
