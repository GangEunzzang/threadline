import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type PluginView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function usePlugins(enabled = true) {
  return useQuery({ queryKey: keys.plugins, queryFn: () => call("plugins.list"), enabled, staleTime: 60_000 });
}

/** Plugins that are on and declare a sidebar panel. */
export function panelsOf(list: PluginView[] | undefined): PluginView[] {
  return (list ?? []).filter((p) => p.enabled && p.manifest.panel);
}

export function useRunPluginCommand() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (v: { id: string; command: string; repo?: string; feature?: FeatureId }) => call("plugins.run", v),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.plugins }),
  });
}
