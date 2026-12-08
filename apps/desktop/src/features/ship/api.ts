import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type PrDraft, type ShipMethod } from "@threadline/api-client";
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
    mutationFn: ({ method, text }: { method: ShipMethod; text?: PrDraft }) => call("ship.run", { repo, id, method, text: text ?? null }),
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
