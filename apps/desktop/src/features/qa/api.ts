import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useSuggestedChecks(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.checks(repo, id), queryFn: () => call("checks.suggest", { repo, id }), staleTime: Infinity });
}

function useFeatureMutation<T>(repo: string, id: FeatureId, fn: (arg: T) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: fn, onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view) });
}

export function useRunChecks(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (command: string) => call("checks.run", { repo, id, command }));
}

export function useVerify(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("qa.verify", { repo, id }));
}

export function useAskForFix(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (text: string) => call("message.send", { repo, id, text, agent: null, allow_commands: true, attachments: [] }));
}

export function useVerifySpec(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("spec.verify", { repo, id }));
}
