import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DesignSystemView, type TokenValue } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useSystem(repo: string) {
  return useQuery({ queryKey: keys.system(repo), queryFn: () => call("ds.get", { repo }) });
}

export function usePresets() {
  return useQuery({ queryKey: keys.presets, queryFn: () => call("ds.presets"), staleTime: Infinity });
}

function useSystemMutation<T>(repo: string, fn: (arg: T) => Promise<DesignSystemView>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (view) => {
      client.setQueryData(keys.system(repo), view);
      void client.invalidateQueries({ queryKey: keys.setup(repo) });
    },
  });
}

export function useFork(repo: string) {
  return useSystemMutation(repo, ({ preset, name }: { preset: string; name: string }) => call("ds.fork", { repo, preset, name }));
}

export function useSaveTokens(repo: string) {
  return useSystemMutation(repo, (tokens: TokenValue[]) => call("ds.save", { repo, tokens }));
}

export function useImport(repo: string) {
  return useSystemMutation(repo, (file: string) => call("ds.import", { repo, file }));
}

export function useFixOffSystem(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("ds.fix", { repo }),
    onSuccess: () => void client.invalidateQueries({ queryKey: keys.features(repo) }),
  });
}
