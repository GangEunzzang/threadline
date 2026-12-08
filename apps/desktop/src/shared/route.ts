import type { FeatureId, RepoInfo } from "@threadline/api-client";
import { create } from "zustand";

export type View = { name: "features" } | { name: "new" } | { name: "feature"; id: FeatureId } | { name: "designs" } | { name: "screen"; screen: string } | { name: "system" } | { name: "system-start" } | { name: "system-edit" };

type RouteState = {
  repo: RepoInfo | null;
  view: View;
  history: View[];
  setRepo: (repo: RepoInfo | null) => void;
  go: (view: View) => void;
  back: () => void;
};

const REPO_KEY = "threadline.repo";

function savedRepo(): RepoInfo | null {
  try {
    const raw = localStorage.getItem(REPO_KEY);
    return raw ? (JSON.parse(raw) as RepoInfo) : null;
  } catch {
    return null;
  }
}

export const useRoute = create<RouteState>((set) => ({
  repo: savedRepo(),
  view: { name: "features" },
  history: [],
  setRepo: (repo) => {
    if (repo) localStorage.setItem(REPO_KEY, JSON.stringify(repo));
    else localStorage.removeItem(REPO_KEY);
    set({ repo, view: { name: "features" }, history: [] });
  },
  go: (view) => set((s) => ({ view, history: [...s.history, s.view].slice(-20) })),
  back: () =>
    set((s) => {
      const prev = s.history[s.history.length - 1];
      return prev ? { view: prev, history: s.history.slice(0, -1) } : { view: { name: "features" } };
    }),
}));
