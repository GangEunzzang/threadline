import { useQuery } from "@tanstack/react-query";
import { call, type HostState, type HostView, type Project, type RepoInfo } from "@threadline/api-client";
import { keys } from "./queryKeys";

const SCHEME = "ssh://";

/** The SSH host alias and the path there, for a repository on a host. */
export function remoteOf(repo: string): { host: string; path: string } | null {
  if (!repo.startsWith(SCHEME)) return null;
  const rest = repo.slice(SCHEME.length);
  const slash = rest.indexOf("/");
  if (slash <= 0) return null;
  return { host: rest.slice(0, slash), path: rest.slice(slash) };
}

export function remoteKey(host: string, path: string) {
  const clean = path.trim();
  return `${SCHEME}${host}${clean.startsWith("/") ? clean : `/${clean}`}`;
}

export function projectOf(projects: Project[] | undefined, repo: string) {
  return projects?.find((p) => p.repos.includes(repo)) ?? null;
}

/** The last part of a repository key, for rows that have no name yet. */
export function repoLabel(repo: string) {
  const path = remoteOf(repo)?.path ?? repo;
  return path.replace(/\/+$/, "").split("/").pop() || repo;
}

export function useProjects(enabled = true) {
  return useQuery({ queryKey: keys.projects, queryFn: () => call("projects.list"), enabled, staleTime: 60_000 });
}

export function useHosts(enabled = true) {
  return useQuery({ queryKey: keys.remoteHosts, queryFn: () => call("remote.list"), enabled, staleTime: 30_000 });
}

export function hostOf(hosts: HostView[] | undefined, repo: string) {
  const r = remoteOf(repo);
  return r ? (hosts?.find((h) => h.alias === r.host) ?? null) : null;
}

export type HostTone = "ok" | "busy" | "bad" | "off";

export function hostTone(state: HostState): HostTone {
  switch (state) {
    case "connected":
      return "ok";
    case "connecting":
    case "installing":
    case "reconnecting":
      return "busy";
    case "failed":
      return "bad";
    case "offline":
      return "off";
  }
}

export type RepoGroup = { project: Project | null; repos: RepoInfo[] };

/** Repositories of one project sit together under its name; the rest stay in the order they were added. */
export function groupRepos(repos: RepoInfo[], projects: Project[]): RepoGroup[] {
  const groups: RepoGroup[] = [];
  for (const repo of repos) {
    const project = projects.find((p) => p.repos.includes(repo.path)) ?? null;
    const group = project ? groups.find((g) => g.project?.id === project.id) : null;
    if (group) group.repos.push(repo);
    else groups.push({ project, repos: [repo] });
  }
  return groups;
}

/** Repositories that can share a feature with `repo`: they live on the same machine. */
export function sameMachine(repo: string, others: string[]) {
  const host = remoteOf(repo)?.host ?? null;
  return others.filter((o) => o !== repo && (remoteOf(o)?.host ?? null) === host);
}
