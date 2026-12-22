import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type LinksView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export const apiLinkKeys = {
  links: (repo: string) => ["api-links", repo] as const,
  screen: (repo: string, screen: string) => ["api-links-screen", repo, screen] as const,
  impact: (repo: string, target: string) => ["api-links-impact", repo, target] as const,
};

/** This repository beside the others of its project, and repositories that seem to belong with it. */
export function useLinks(repo: string) {
  return useQuery({
    queryKey: apiLinkKeys.links(repo),
    queryFn: () => call("api_links.get", { repo }),
    refetchInterval: (q) => (q.state.data && (q.state.data.suggesting || q.state.data.own.scanning || q.state.data.repos.some((r) => r.scanning)) ? 800 : false),
    retry: false,
  });
}

export function useScreenUses(repo: string, screen: string) {
  return useQuery({ queryKey: apiLinkKeys.screen(repo, screen), queryFn: () => call("api_links.screen", { repo, screen }), refetchInterval: (q) => (q.state.data?.scanning ? 800 : false), staleTime: 15_000, retry: false });
}

export type ImpactOf = { id: FeatureId } | { thread: string };

export function useImpact(repo: string, of: ImpactOf, stamp: number) {
  const target = "id" in of ? `feature:${of.id}` : `thread:${of.thread}`;
  return useQuery({
    queryKey: [...apiLinkKeys.impact(repo, target), stamp],
    queryFn: () => call("api_links.impact", { repo, ...of }),
    refetchInterval: (q) => (q.state.data?.scanning ? 1_500 : false),
    staleTime: 15_000,
    retry: false,
  });
}

/** Connecting and disconnecting repositories: a project is made the first time. */
export function useConnect(repo: string, name: string) {
  const client = useQueryClient();
  const done = () => {
    void client.invalidateQueries({ queryKey: keys.projects });
    void client.invalidateQueries({ queryKey: ["api-links"] });
    void client.invalidateQueries({ queryKey: ["api-links-screen"] });
    void client.invalidateQueries({ queryKey: ["api-links-impact"] });
    void client.invalidateQueries({ queryKey: ["domain-endpoint"] });
  };
  return {
    connect: useMutation({
      mutationFn: async ({ view, other }: { view: LinksView; other: string }) => {
        if (view.project) await call("projects.add_repo", { project: view.project.id, other });
        else await call("projects.create", { name, repos: [repo, other] });
      },
      onSuccess: done,
    }),
    disconnect: useMutation({
      mutationFn: async ({ view, other }: { view: LinksView; other: string }) => {
        if (view.project) await call("projects.remove_repo", { project: view.project.id, other });
      },
      onSuccess: done,
    }),
  };
}
