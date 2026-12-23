import { useQueries } from "@tanstack/react-query";
import { call, type FeatureView, type RepoInfo, type RepoState, type RunRecord } from "@threadline/api-client";
import { collected, useThreadsOf } from "../../entities/outside";
import { useTermAgents } from "../../entities/term-agent";
import { keys } from "../../shared/queryKeys";
import { headOf, useRepoHealths } from "../../shared/repoHealth";
import { useRoute } from "../../shared/route";
import { collapseDone, doneKey, isUnreadEntry, rowsOf, sortDone, useDoneInbox, waitsOnYou, workCounts, type DoneItem, type WorkCounts, type WorkRow } from "./model";

/** `gone`: the repository's folder can't be read, so nothing was asked of it. */
export type RepoLoad<T> = { repo: RepoInfo; data: T | undefined; pending: boolean; error: Error | null; gone: Exclude<RepoState, "ready"> | null; head: string; refetch: () => void };

function useReadable(repos: RepoInfo[], enabled: boolean) {
  const healths = useRepoHealths(repos, enabled);
  return repos.map((r) => {
    const h = healths.get(r.path);
    const gone = h && h.state !== "ready" ? h.state : null;
    return { checked: healths.has(r.path), gone, head: headOf(r, h ?? undefined) };
  });
}

/** Every repository in the sidebar, with its features. Same queries as the sidebar, so thread events keep them live. */
export function useAllFeatures(enabled = true) {
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const readable = useReadable(repos, enabled);
  return useQueries({
    queries: repos.map((repo, i) => ({
      queryKey: keys.features(repo.path),
      queryFn: () => call("features.list", { repo: repo.path }),
      enabled: enabled && !!readable[i]?.checked && !readable[i]?.gone,
      refetchInterval: repo.path === current?.path ? (false as const) : 30_000,
    })),
    combine: (results) => results.map((r, i): RepoLoad<NonNullable<typeof r.data>> => ({ repo: repos[i] as RepoInfo, data: r.data, pending: r.isPending && !readable[i]?.gone, error: r.error, gone: readable[i]?.gone ?? null, head: readable[i]?.head ?? "", refetch: () => void r.refetch() })),
  });
}

export function useAllFinished(enabled = true) {
  const repos = useRoute((s) => s.repos);
  const readable = useReadable(repos, enabled);
  return useQueries({
    queries: repos.map((repo, i) => ({
      queryKey: keys.workFinished(repo.path),
      queryFn: () => call("work.finished", { repo: repo.path }),
      enabled: enabled && !!readable[i]?.checked && !readable[i]?.gone,
      refetchInterval: 30_000,
    })),
    combine: (results) => results.map((r, i): RepoLoad<NonNullable<typeof r.data>> => ({ repo: repos[i] as RepoInfo, data: r.data, pending: r.isPending && !readable[i]?.gone, error: r.error, gone: readable[i]?.gone ?? null, head: readable[i]?.head ?? "", refetch: () => void r.refetch() })),
  });
}

/** Every sidebar repository's features as rows, with their terminals: the rows every count is made from. */
export function useWorkRows(enabled = true): WorkRow[] {
  const terminals = useTermAgents(enabled).data;
  return useAllFeatures(enabled).flatMap((l) => (l.data ? rowsOf(l.repo, l.data, terminals) : []));
}

/** The numbers about work across every repository, for the sidebar, the Dock badge, the Brief and All work. */
export function useWorkCounts(enabled: boolean): WorkCounts {
  const loads = useAllFeatures(enabled);
  const terminals = useTermAgents(enabled).data;
  const threads = useThreadsOf(loads.filter((l) => l.data).map((l) => l.repo), enabled);
  const rows = loads.flatMap((l) => (l.data ? rowsOf(l.repo, l.data, terminals) : []));
  return workCounts(rows, threads.flatMap((o) => collected(o.data)));
}

/** What waits on you across every repository, for the sidebar and the Dock badge. */
export function useNeedsYouCount(enabled: boolean): number {
  return useWorkCounts(enabled).needs;
}

/** What waits on you in one repository, for the count beside Features. */
export function useRepoNeedsYou(repo: RepoInfo | null | undefined, features: FeatureView[] | undefined, enabled = true): number {
  const terminals = useTermAgents(enabled && !!repo).data;
  return repo && features ? rowsOf(repo, features, terminals).filter(waitsOnYou).length : 0;
}

export function useDoneItems(enabled = true) {
  const loads = useAllFinished(enabled);
  const archived = useDoneInbox((s) => s.archived);
  const hidden = new Set(archived);
  const items: DoneItem[] = loads.flatMap((l) => (l.data ?? []).filter((item) => !hidden.has(doneKey(l.repo.path, item))).map((item) => ({ repo: l.repo, item })));
  return { loads, items };
}

/** Finished work not looked at yet: the number beside Finished in the sidebar, in All work's header and in its own headline. */
export function useUnreadDoneCount(enabled: boolean): number {
  const { items } = useDoneItems(enabled);
  const since = useDoneInbox((s) => s.since);
  const marks = useDoneInbox((s) => s.marks);
  return collapseDone(sortDone(items)).filter((e) => isUnreadEntry({ since, marks }, e)).length;
}

/** Whether any sidebar repository has a feature; null until every readable one has answered. */
export function useAnyFeature(enabled: boolean): boolean | null {
  const loads = useAllFeatures(enabled);
  if (loads.some((l) => (l.data?.length ?? 0) > 0)) return true;
  return loads.some((l) => l.pending) ? null : false;
}

/** Agent runs of every sidebar repository, by `repo#FEAT-1`, for the Cost column; nothing is asked while it is off. */
export function useRunsByFeature(enabled: boolean): Map<string, RunRecord[]> | null {
  const repos = useRoute((s) => s.repos);
  const readable = useReadable(repos, enabled);
  const loads = useQueries({
    queries: repos.map((repo, i) => ({
      queryKey: keys.runs(repo.path),
      queryFn: () => call("runs.list", { repo: repo.path }),
      enabled: enabled && !!readable[i]?.checked && !readable[i]?.gone,
      refetchInterval: 30_000,
    })),
  });
  if (!enabled) return null;
  const out = new Map<string, RunRecord[]>();
  loads.forEach((l, i) => {
    for (const r of l.data ?? []) {
      if (!r.feature) continue;
      const key = `${repos[i]?.path}#${r.feature}`;
      out.set(key, [...(out.get(key) ?? []), r]);
    }
  });
  return out;
}
