import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useProviders(repo: string, enabled: boolean) {
  return useQuery({ queryKey: keys.cloudProviders(repo), queryFn: () => call("cloud.providers", { repo }), enabled, staleTime: 30_000 });
}

function useFeatureAction<T>(repo: string, id: FeatureId, fn: (arg: T) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: fn, onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view) });
}

export function useCloudActions(repo: string, id: FeatureId) {
  return {
    start: useFeatureAction(repo, id, ({ provider, idleMin }: { provider: string; idleMin: number }) => call("cloud.start", { repo, id, provider, idle_min: idleMin })),
    stop: useFeatureAction(repo, id, () => call("cloud.stop", { repo, id })),
    resume: useFeatureAction(repo, id, () => call("cloud.resume", { repo, id })),
    back: useFeatureAction(repo, id, () => call("cloud.back", { repo, id })),
    remove: useFeatureAction(repo, id, () => call("cloud.remove", { repo, id })),
    install: useFeatureAction(repo, id, (agent: string) => call("cloud.install", { repo, id, agent })),
    shell: useMutation({ mutationFn: () => call("cloud.shell", { repo, id }) }),
  };
}
