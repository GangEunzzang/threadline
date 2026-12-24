import type { FeatureId, RepoInfo } from "@threadline/api-client";
import { create } from "zustand";

/** The pages of Settings. Each is a stable link: `go({ name: "settings", at: "notion" })`. */
export type SettingsSection = "general" | "appearance" | "notifications" | "voice" | "mac" | "devices" | "usage" | "agents" | "accounts" | "agent-tools" | "agent-links" | "git" | "issues" | "notion" | "confluence" | "bots" | "repo-work" | "repo-storage" | "privacy" | "diagnostics" | "updates";

export type View = { name: "work" } | { name: "done" } | { name: "brief" } | { name: "review" } | { name: "report" } | { name: "features" } | { name: "new"; from?: "issue" } | { name: "feature"; id: FeatureId } | { name: "workers"; id: FeatureId } | { name: "thread"; id: string } | { name: "designs" } | { name: "screen"; screen: string } | { name: "design"; screen: string } | { name: "system" } | { name: "system-start" } | { name: "system-edit" } | { name: "inbox" } | { name: "settings"; at?: SettingsSection } | { name: "agent-tools" } | { name: "bots" } | { name: "shortcuts" } | { name: "agents" } | { name: "resources" } | { name: "ports" } | { name: "map" } | { name: "domain"; domain: string; method?: string; path?: string; file?: string } | { name: "releases" } | { name: "automations" } | { name: "sessions" } | { name: "docs"; path?: string; anchor?: string; view?: "health" | "ask" | "notion"; q?: string; db?: string } | { name: "rules"; file?: string } | { name: "decisions"; id?: string } | { name: "issues"; id?: string } | { name: "plugin"; id: string };

/** Pages that belong to no repository: the sidebar's repository row stays current but not highlighted on them. */
export const GLOBAL_VIEWS = new Set<View["name"]>(["work", "done", "brief", "review", "report", "settings", "agent-tools", "bots", "shortcuts", "agents", "resources", "ports"]);

type RouteState = {
  repo: RepoInfo | null;
  view: View;
  history: View[];
  setRepo: (repo: RepoInfo | null) => void;
  /** Repositories kept in the sidebar, in the order they were added. */
  repos: RepoInfo[];
  /** Puts repositories in the sidebar without switching to them. */
  addRepos: (added: RepoInfo[]) => void;
  removeRepo: (path: string) => void;
  /** Points a sidebar repository at where its folder is now, keeping its place in the list. */
  replaceRepo: (from: string, repo: RepoInfo) => void;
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
const pageKey = (repo: string) => `threadline.page.${repo}`;

function savedView(repo: RepoInfo | null): View {
  if (!repo) return { name: "features" };
  try {
    const raw = localStorage.getItem(viewKey(repo.path));
    return raw ? (JSON.parse(raw) as View) : { name: "features" };
  } catch {
    return { name: "features" };
  }
}

/** The repository's own page to land on when switching to it: never a page that belongs to no repository, such as Settings. */
function savedPage(repo: RepoInfo | null): View {
  if (!repo) return { name: "features" };
  try {
    const raw = localStorage.getItem(pageKey(repo.path)) ?? localStorage.getItem(viewKey(repo.path));
    const view = raw ? (JSON.parse(raw) as View) : null;
    return view && !GLOBAL_VIEWS.has(view.name) ? view : { name: "features" };
  } catch {
    return { name: "features" };
  }
}

function remember(repo: RepoInfo | null, view: View) {
  if (!repo || view.name === "new") return;
  localStorage.setItem(viewKey(repo.path), JSON.stringify(view));
  if (!GLOBAL_VIEWS.has(view.name)) localStorage.setItem(pageKey(repo.path), JSON.stringify(view));
}

const REPOS_KEY = "threadline.repos";

function savedRepos(current: RepoInfo | null): RepoInfo[] {
  let list: RepoInfo[] = [];
  try {
    list = JSON.parse(localStorage.getItem(REPOS_KEY) ?? "[]") as RepoInfo[];
  } catch {
    list = [];
  }
  return current && !list.some((r) => r.path === current.path) ? [...list, current] : list;
}

function keepRepos(list: RepoInfo[]) {
  localStorage.setItem(REPOS_KEY, JSON.stringify(list));
}

const initialRepo = savedRepo();

export const useRoute = create<RouteState>((set) => ({
  repo: initialRepo,
  view: savedView(initialRepo),
  history: [],
  repos: savedRepos(initialRepo),
  setRepo: (repo) =>
    set((s) => {
      if (repo) localStorage.setItem(REPO_KEY, JSON.stringify(repo));
      else localStorage.removeItem(REPO_KEY);
      const repos = repo ? (s.repos.some((r) => r.path === repo.path) ? s.repos.map((r) => (r.path === repo.path ? repo : r)) : [...s.repos, repo]) : s.repos;
      keepRepos(repos);
      const view = savedPage(repo);
      remember(repo, view);
      return { repo, view, history: [], repos };
    }),
  addRepos: (added) =>
    set((s) => {
      const repos = [...s.repos, ...added.filter((a) => !s.repos.some((r) => r.path === a.path))];
      keepRepos(repos);
      return { repos };
    }),
  removeRepo: (path) =>
    set((s) => {
      const repos = s.repos.filter((r) => r.path !== path);
      keepRepos(repos);
      if (s.repo?.path !== path) return { repos };
      const next = repos[0] ?? null;
      if (next) localStorage.setItem(REPO_KEY, JSON.stringify(next));
      else localStorage.removeItem(REPO_KEY);
      const view = savedPage(next);
      remember(next, view);
      return { repos, repo: next, view, history: [] };
    }),
  replaceRepo: (from, repo) =>
    set((s) => {
      const repos = s.repos.flatMap((r) => (r.path === from ? [repo] : r.path === repo.path ? [] : [r]));
      keepRepos(repos);
      if (s.repo?.path !== from) return { repos };
      localStorage.setItem(REPO_KEY, JSON.stringify(repo));
      remember(repo, s.view);
      return { repos, repo };
    }),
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
