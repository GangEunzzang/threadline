import { useQueries, useQuery } from "@tanstack/react-query";
import { call, type RepoHealth, type RepoInfo } from "@threadline/api-client";
import { keys } from "./queryKeys";

const options = (path: string, enabled: boolean) => ({
  queryKey: keys.repoHealth(path),
  queryFn: () => call("repo.check", { path }),
  enabled: enabled && !!path,
  staleTime: 15_000,
  refetchInterval: 60_000,
  refetchOnWindowFocus: true,
  retry: false,
});

/** Ready unless the service said otherwise; a check that couldn't run (a host offline) doesn't hide the repository. */
export const isReady = (health: RepoHealth | undefined) => !health || health.state === "ready";

/** What a repository row shows under its name: the live branch or short commit, never a bare "HEAD". */
export function headOf(repo: RepoInfo, health: RepoHealth | undefined): string {
  if (health) return health.head ?? "";
  return repo.branch === "HEAD" ? "" : repo.branch;
}

/** `readable`: checked and ready, so asking the service about it won't fail. */
export function useRepoHealth(path: string | undefined, enabled: boolean) {
  const q = useQuery(options(path ?? "", enabled));
  const checking = enabled && !!path && q.isPending;
  return { health: q.data, checking, readable: enabled && !!path && !checking && isReady(q.data) };
}

/** Each repository's health once checked; null when the check itself failed, absent while it runs. */
export function useRepoHealths(repos: RepoInfo[], enabled: boolean): Map<string, RepoHealth | null> {
  return useQueries({
    queries: repos.map((r) => options(r.path, enabled)),
    combine: (results) => new Map(results.flatMap((r, i) => (repos[i] && !r.isPending ? [[repos[i].path, r.data ?? null] as const] : []))),
  });
}
