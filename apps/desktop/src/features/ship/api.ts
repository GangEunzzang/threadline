import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type MergeStyle, type PrDraft, type PrStatus, type ShipMethod } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useShipOptions(repo: string, id: FeatureId, version: number, enabled: boolean) {
  return useQuery({
    queryKey: keys.shipOptions(repo, id, version),
    queryFn: () => call("ship.options", { repo, id }),
    enabled,
    refetchOnWindowFocus: true,
  });
}

export function useShip(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ method, text, draft }: { method: ShipMethod; text?: PrDraft; draft?: boolean }) => call("ship.run", { repo, id, method, text: text ?? null, draft }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useDraft(repo: string, id: FeatureId, version: number, enabled: boolean) {
  return useQuery({ queryKey: ["pr-draft", repo, id, version], queryFn: () => call("ship.draft", { repo, id }), enabled, staleTime: Infinity });
}

export function usePrStatus(repo: string, id: FeatureId, url: string | null) {
  return useQuery({
    queryKey: ["pr-status", repo, id, url],
    queryFn: () => call("pr.status", { repo, id }),
    enabled: !!url,
    refetchInterval: (q) => (q.state.data?.checks.some((c) => c.state === "pending") ? 20_000 : 60_000),
  });
}

export function usePrFeedback(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("pr.feedback", { repo, id }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useThreadEvents(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.thread(repo, id), queryFn: () => call("feature.thread", { repo, id }), staleTime: Infinity });
}

type PrAction = { kind: "merge"; method: MergeStyle; auto: boolean } | { kind: "auto_off" } | { kind: "ready" };

export function usePrAction(repo: string, id: FeatureId, url: string | null) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: PrAction) =>
      a.kind === "merge" ? call("pr.merge", { repo, id, method: a.method, auto: a.auto }) : a.kind === "ready" ? call("pr.ready", { repo, id }) : call("pr.auto_off", { repo, id }),
    onSuccess: (status: PrStatus) => {
      client.setQueryData(["pr-status", repo, id, url], status);
      void client.invalidateQueries({ queryKey: keys.feature(repo, id) });
    },
  });
}

const METHOD_KEY = "threadline.merge-method";

/** The merge method last used in this repository, kept on this Mac. */
export function savedMethod(repo: string): MergeStyle | null {
  try {
    const all = JSON.parse(localStorage.getItem(METHOD_KEY) ?? "{}") as Record<string, MergeStyle>;
    return all[repo] ?? null;
  } catch {
    return null;
  }
}

export function saveMethod(repo: string, method: MergeStyle) {
  try {
    const all = JSON.parse(localStorage.getItem(METHOD_KEY) ?? "{}") as Record<string, MergeStyle>;
    localStorage.setItem(METHOD_KEY, JSON.stringify({ ...all, [repo]: method }));
  } catch {
    return;
  }
}
