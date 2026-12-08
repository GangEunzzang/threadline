import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type ShipMethod } from "@threadline/api-client";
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
    mutationFn: (method: ShipMethod) => call("ship.run", { repo, id, method }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}
