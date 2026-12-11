import { useQueries } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { needOf } from "../../entities/feature";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { doneKey, isUnreadDone, useDoneInbox, type DoneItem } from "./model";

export type RepoLoad<T> = { repo: RepoInfo; data: T | undefined; pending: boolean; error: Error | null; refetch: () => void };

/** Every repository in the sidebar, with its features. Same queries as the sidebar, so thread events keep them live. */
export function useAllFeatures(enabled = true) {
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  return useQueries({
    queries: repos.map((repo) => ({
      queryKey: keys.features(repo.path),
      queryFn: () => call("features.list", { repo: repo.path }),
      enabled,
      refetchInterval: repo.path === current?.path ? (false as const) : 30_000,
    })),
    combine: (results) => results.map((r, i): RepoLoad<NonNullable<typeof r.data>> => ({ repo: repos[i] as RepoInfo, data: r.data, pending: r.isPending, error: r.error, refetch: () => void r.refetch() })),
  });
}

export function useAllFinished(enabled = true) {
  const repos = useRoute((s) => s.repos);
  return useQueries({
    queries: repos.map((repo) => ({
      queryKey: keys.workFinished(repo.path),
      queryFn: () => call("work.finished", { repo: repo.path }),
      enabled,
      refetchInterval: 30_000,
    })),
    combine: (results) => results.map((r, i): RepoLoad<NonNullable<typeof r.data>> => ({ repo: repos[i] as RepoInfo, data: r.data, pending: r.isPending, error: r.error, refetch: () => void r.refetch() })),
  });
}

/** Features waiting on you across every repository, for the sidebar and the Dock badge. */
export function useNeedsYouCount(enabled: boolean): number {
  return useAllFeatures(enabled).reduce((n, r) => n + (r.data ?? []).filter((f) => f.group !== "shipped" && needOf(f) !== null).length, 0);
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
