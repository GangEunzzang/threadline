import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useFeature(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.feature(repo, id), queryFn: () => call("feature.get", { repo, id }) });
}

export function useThread(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.thread(repo, id), queryFn: () => call("feature.thread", { repo, id }), staleTime: Infinity });
}

export function useSend(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ text, agent, allowCommands }: { text: string; agent: string; allowCommands: boolean }) =>
      call("message.send", { repo, id, text, agent, allow_commands: allowCommands }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useStop(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: () => call("run.stop", { repo, id }) });
}
