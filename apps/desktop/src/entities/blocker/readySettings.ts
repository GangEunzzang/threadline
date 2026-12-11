import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ReadySettings } from "@threadline/api-client";

const key = (repo: string) => ["ready-settings", repo];

/** What getting ready may do without asking in this repository. */
export function useReadySettings(repo: string) {
  return useQuery({ queryKey: key(repo), queryFn: () => call("map.ready_settings", { repo }) });
}

export function useSetReadySettings(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (settings: ReadySettings) => call("map.set_ready_settings", { repo, settings }),
    onSuccess: (s) => client.setQueryData(key(repo), s),
  });
}
