import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AutomationsView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useAutomations(repo: string) {
  return useQuery({ queryKey: keys.automations(repo), queryFn: () => call("automations.list", { repo }), refetchInterval: 60_000 });
}

/** Every automation action answers with the new list, which replaces the cached one. */
export function useAutomationAction<A>(repo: string, run: (args: A) => Promise<AutomationsView>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: run,
    onSuccess: (v) => {
      client.setQueryData(keys.automations(repo), v);
      void client.invalidateQueries({ queryKey: keys.features(repo) });
    },
  });
}
