import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type CiSettings, type CiView, type PrWatch, type RepoInfo } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

const list = (repo: string, client: ReturnType<typeof useQueryClient>) => () => {
  const stuck = client.getQueryData<CiView>(keys.ci(repo))?.problem;
  return call("ci.list", stuck && (stuck.kind === "no_cli" || stuck.kind === "signed_out") ? { repo, refresh: true } : { repo });
};

/** Remote checks of your open pull requests in a repository. Daemon events keep it fresh; the interval is a safety net. */
export function useCi(repo: string, enabled = true) {
  const client = useQueryClient();
  return useQuery({ queryKey: keys.ci(repo), queryFn: list(repo, client), enabled, staleTime: 20_000, refetchInterval: 60_000 });
}

/** The same for several repositories at once, in the order given. */
export function useCiOf(repos: RepoInfo[], enabled = true) {
  const client = useQueryClient();
  return useQueries({
    queries: repos.map((repo) => ({ queryKey: keys.ci(repo.path), queryFn: list(repo.path, client), enabled, staleTime: 20_000, refetchInterval: 60_000 })),
    combine: (results) => results.map((r, i) => ({ repo: repos[i] as RepoInfo, data: r.data })),
  });
}

/** One pull request with the relevant part of its failing jobs' logs; read again when a new commit is checked. */
export function useCiDetail(repo: string, pr: PrWatch, enabled = true) {
  return useQuery({ queryKey: keys.ciDetail(repo, pr.number, pr.head), queryFn: () => call("ci.get", { repo, pr: String(pr.number) }), enabled, staleTime: 5 * 60_000 });
}

export function useRefreshCi(repo: string) {
  const client = useQueryClient();
  return useMutation({ mutationFn: () => call("ci.list", { repo, refresh: true }), onSuccess: (view) => client.setQueryData(keys.ci(repo), view) });
}

export function useSetCi(repo: string) {
  const client = useQueryClient();
  return useMutation({ mutationFn: (settings: CiSettings) => call("ci.set", { repo, settings }), onSuccess: (view) => client.setQueryData(keys.ci(repo), view) });
}

export function useSendCi(repo: string) {
  return useMutation({ mutationFn: (pr: number) => call("ci.send", { repo, pr: String(pr) }) });
}
