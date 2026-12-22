import { useQuery } from "@tanstack/react-query";
import { call, type RepoKind } from "@threadline/api-client";

/**
 * Whether the repository has screens, backend code or both, from the same reading of the code as the domain map.
 * `undefined` while that reading is still running.
 */
export function useRepoKind(repo: string): RepoKind | undefined {
  const domains = useQuery({
    queryKey: ["domains", repo] as const,
    queryFn: () => call("domains.get", { repo }),
    refetchInterval: (q) => (q.state.data?.scanning ? 800 : false),
    staleTime: 15_000,
  });
  if (domains.error) return "unknown";
  return domains.data && !domains.data.scanning ? domains.data.kind : undefined;
}

/** A repository with backend code and no screens: previews, devices, journeys and design don't apply to it. */
export function screenless(kind: RepoKind | undefined): boolean {
  return kind === "backend";
}
