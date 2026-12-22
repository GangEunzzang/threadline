import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DomainEdit, type DomainsView } from "@threadline/api-client";

export const domainKeys = {
  all: (repo: string) => ["domains", repo] as const,
  page: (repo: string, id: string, query: string, method: string | null) => ["domain", repo, id, query, method] as const,
  endpoint: (repo: string, method: string, path: string) => ["domain-endpoint", repo, method, path] as const,
  source: (repo: string, path: string, line: number) => ["domain-source", repo, path, line] as const,
};

export function useDomains(repo: string) {
  return useQuery({
    queryKey: domainKeys.all(repo),
    queryFn: () => call("domains.get", { repo }),
    refetchInterval: (q) => (q.state.data?.scanning ? 800 : 15_000),
  });
}

/** A domain with its endpoints a page at a time: the first page carries everything else on the domain's page. */
export function useDomain(repo: string, id: string, query: string, method: string | null) {
  return useInfiniteQuery({
    queryKey: domainKeys.page(repo, id, query, method),
    queryFn: ({ pageParam }) => call("domains.domain", { repo, id, query, method: method ?? undefined, offset: pageParam }),
    initialPageParam: 0,
    getNextPageParam: (last) => {
      const shown = last.endpoints.offset + last.endpoints.items.length;
      return shown < last.endpoints.matching ? shown : undefined;
    },
    placeholderData: keepPreviousData,
    retry: false,
  });
}

export function useEndpoint(repo: string, method: string, path: string) {
  return useQuery({ queryKey: domainKeys.endpoint(repo, method, path), queryFn: () => call("domains.endpoint", { repo, method, path }), retry: false });
}

export function useSource(repo: string, path: string | null, line: number) {
  return useQuery({ queryKey: domainKeys.source(repo, path ?? "", line), queryFn: () => call("domains.source", { repo, path: path ?? "", line }), enabled: !!path, retry: false, staleTime: 30_000 });
}

export function useDomainActions(repo: string) {
  const client = useQueryClient();
  const done = (v: DomainsView) => {
    client.setQueryData(domainKeys.all(repo), v);
    void client.invalidateQueries({ queryKey: ["domain", repo] });
  };
  return {
    edit: useMutation({ mutationFn: (edit: DomainEdit) => call("domains.edit", { repo, edit }), onSuccess: done }),
    rescan: useMutation({ mutationFn: () => call("domains.rescan", { repo }), onSuccess: done }),
    seen: useMutation({ mutationFn: (id: number) => call("domains.seen", { repo, id }), onSuccess: done }),
  };
}
