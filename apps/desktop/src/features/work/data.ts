import { useQueries } from "@tanstack/react-query";
import { call, type RepoInfo, type RepoState, type RunRecord } from "@threadline/api-client";
import { needOf } from "../../entities/feature";
import { mostUrgent, ofFeature, useTermAgents } from "../../entities/term-agent";
import { keys } from "../../shared/queryKeys";
import { headOf, useRepoHealths } from "../../shared/repoHealth";
import { useRoute } from "../../shared/route";
import { doneKey, isUnreadDone, useDoneInbox, type DoneItem } from "./model";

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

/** Features waiting on you across every repository, for the sidebar and the Dock badge. */
export function useNeedsYouCount(enabled: boolean): number {
  const terminals = useTermAgents(enabled).data;
  const waiting = (repo: string, id: string) => mostUrgent(ofFeature(terminals, repo, id))?.state === "waiting";
  return useAllFeatures(enabled).reduce((n, r) => n + (r.data ?? []).filter((f) => f.group !== "shipped" && (needOf(f) !== null || waiting(r.repo.path, f.id))).length, 0);
}

export function useDoneItems(enabled = true) {
  const loads = useAllFinished(enabled);
  const archived = useDoneInbox((s) => s.archived);
  const hidden = new Set(archived);
  const items: DoneItem[] = loads.flatMap((l) => (l.data ?? []).filter((item) => !hidden.has(doneKey(l.repo.path, item))).map((item) => ({ repo: l.repo, item })));
  return { loads, items };
}

export function useUnreadDoneCount(enabled: boolean): number {
  const { items } = useDoneItems(enabled);
  const since = useDoneInbox((s) => s.since);
  const marks = useDoneInbox((s) => s.marks);
  return items.filter((d) => isUnreadDone({ since, marks }, doneKey(d.repo.path, d.item), d.item.at_ms)).length;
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
