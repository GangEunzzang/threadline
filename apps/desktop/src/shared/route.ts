import type { FeatureId, RepoInfo } from "@threadline/api-client";
import { create } from "zustand";

export type View = { name: "features" } | { name: "new" } | { name: "feature"; id: FeatureId } | { name: "designs" } | { name: "screen"; screen: string } | { name: "system" } | { name: "system-start" } | { name: "system-edit" } | { name: "inbox" } | { name: "settings" } | { name: "agents" } | { name: "map" };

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

const viewKey = (repo: string) => `threadline.view.${repo}`;

function savedView(repo: RepoInfo | null): View {
  if (!repo) return { name: "features" };
  try {
    const raw = localStorage.getItem(viewKey(repo.path));
    return raw ? (JSON.parse(raw) as View) : { name: "features" };
  } catch {
    return { name: "features" };
  }
}

function remember(repo: RepoInfo | null, view: View) {
  if (repo && view.name !== "new") localStorage.setItem(viewKey(repo.path), JSON.stringify(view));
}

const initialRepo = savedRepo();

export const useRoute = create<RouteState>((set) => ({
  repo: initialRepo,
  view: savedView(initialRepo),
  history: [],
  setRepo: (repo) => {
    if (repo) localStorage.setItem(REPO_KEY, JSON.stringify(repo));
    else localStorage.removeItem(REPO_KEY);
    set({ repo, view: savedView(repo), history: [] });
  },
  go: (view) =>
    set((s) => {
      remember(s.repo, view);
      return { view, history: [...s.history, s.view].slice(-20) };
    }),
  back: () =>
    set((s) => {
      const prev = s.history[s.history.length - 1];
      return prev ? { view: prev, history: s.history.slice(0, -1) } : { view: { name: "features" } };
    }),
}));
