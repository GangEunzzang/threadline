import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type CaptureSettings, type RepoInfo } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export { collected, isSettled, storedParts, liveOf, outsideRollUp, threadCounts, threadHas, threadMatches, threadTag, type OutsideRollUp, type ThreadCounts, type ThreadFilter } from "./model";
export { ThreadMark, threadStateText, useThreadStateText } from "./ThreadMark";

/** Agent sessions outside Threadline that are working or waiting right now, in every collected repository. */
export function useLiveSessions(enabled = true) {
  return useQuery({ queryKey: keys.outsideLive, queryFn: () => call("capture.live"), enabled, staleTime: 30_000, refetchInterval: 60_000 });
}

export function useThreads(repo: string, enabled = true) {
  return useQuery({ queryKey: keys.threads(repo), queryFn: () => call("threads.list", { repo }), enabled, staleTime: 15_000, refetchInterval: 20_000 });
}

/**
 * Collected threads of several repositories at once, in the order given.
 * The sidebar's count keeps this list in the cache from the start, so a screen that opens later asks again rather than show what was read before anything was collected.
 */
export function useThreadsOf(repos: RepoInfo[], enabled = true) {
  return useQueries({
    queries: repos.map((repo) => ({ queryKey: keys.threads(repo.path), queryFn: () => call("threads.list", { repo: repo.path }), enabled, staleTime: 15_000, refetchInterval: 20_000, refetchOnMount: "always" as const })),
    combine: (results) => results.map((r, i) => ({ repo: repos[i] as RepoInfo, data: r.data, pending: r.isPending })),
  });
}

export function useThread(repo: string, id: string) {
  return useQuery({ queryKey: keys.thread_(repo, id), queryFn: () => call("threads.get", { repo, id }) });
}

export function useCapture(repo: string, enabled = true) {
  return useQuery({ queryKey: keys.collecting(repo), queryFn: () => call("capture.get", { repo }), enabled, refetchInterval: (q) => (q.state.data?.collecting ? 1500 : false) });
}

export function useSetCapture(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ consent, ...settings }: CaptureSettings & { consent?: string }) => call("capture.set", { repo, settings, ...(consent ? { consent } : {}) }),
    onSuccess: (view) => {
      client.setQueryData(keys.collecting(repo), view);
      void client.invalidateQueries({ queryKey: keys.threads(repo) });
      void client.invalidateQueries({ queryKey: keys.outsideLive });
      void client.invalidateQueries({ queryKey: keys.agentHooks });
    },
  });
}
