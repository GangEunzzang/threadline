import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ReleasesView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useReleases(repo: string) {
  return useQuery({
    queryKey: keys.releases(repo),
    queryFn: () => call("releases.get", { repo }),
    refetchInterval: (q) => (q.state.data?.releases.some((r) => r.state === "running") ? 1000 : 15_000),
  });
}

export function useReleaseDraft(repo: string, enabled: boolean) {
  return useQuery({ queryKey: keys.releaseDraft(repo), queryFn: () => call("release.draft", { repo }), enabled, staleTime: 0 });
}

/** Every release action answers with the new view, which replaces the cached one. */
export function useReleaseAction<A>(repo: string, run: (args: A) => Promise<ReleasesView>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: run,
    onSuccess: (v) => {
      client.setQueryData(keys.releases(repo), v);
      void client.invalidateQueries({ queryKey: keys.releaseDraft(repo) });
    },
  });
}
