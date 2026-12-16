import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AttemptAgent, type AttemptsView, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useAttempts(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.attempts(repo, id), queryFn: () => call("attempts.get", { repo, id }) });
}

function useSettle(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return (view: AttemptsView) => {
    client.setQueryData(keys.attempts(repo, id), view);
    void client.invalidateQueries({ queryKey: keys.feature(repo, id) });
    void client.invalidateQueries({ queryKey: keys.thread(repo, id) });
    void client.invalidateQueries({ queryKey: keys.features(repo) });
    void client.invalidateQueries({ queryKey: keys.workers(repo, id) });
  };
}

export function useStartAttempts(repo: string, id: FeatureId) {
  const settle = useSettle(repo, id);
  return useMutation({
    mutationFn: ({ attempts, task }: { attempts: AttemptAgent[]; task?: string }) => call("attempts.start", { repo, id, attempts, task }),
    onSuccess: settle,
  });
}

export function useCompareAttempts(repo: string, id: FeatureId) {
  const settle = useSettle(repo, id);
  return useMutation({ mutationFn: (agent?: string) => call("attempts.compare", { repo, id, agent }), onSuccess: settle });
}

export function usePickAttempt(repo: string, id: FeatureId) {
  const settle = useSettle(repo, id);
  return useMutation({
    mutationFn: ({ winner, keep }: { winner?: FeatureId; keep: FeatureId[] }) => call("attempts.pick", { repo, id, winner, keep }),
    onSuccess: settle,
  });
}

export function useAttemptDiff(repo: string, id: FeatureId, attempt: FeatureId | null, version: number) {
  return useQuery({
    queryKey: keys.attemptDiff(repo, id, attempt ?? "", version),
    queryFn: () => call("attempts.diff", { repo, id, attempt: attempt as FeatureId }),
    enabled: !!attempt,
    staleTime: 30_000,
  });
}

export function useModelsList(repo: string) {
  return useQuery({ queryKey: keys.models(repo), queryFn: () => call("models.list", { repo }), staleTime: 5 * 60_000 });
}
