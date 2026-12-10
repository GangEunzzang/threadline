import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";

const KEY = ["resources"] as const;

/** `full` is the Resources screen: the daemon samples every 2 s while it is asked and lists feature folders. */
export function useResources(full: boolean, enabled = true) {
  return useQuery({
    queryKey: [...KEY, full],
    queryFn: () => call("resources.get", { full }),
    refetchInterval: full ? 2_000 : 15_000,
    enabled,
  });
}

function useAct<V, R>(fn: (v: V) => Promise<R>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: KEY });
      void client.invalidateQueries({ queryKey: ["preview"] });
    },
  });
}

export const useStopPart = () => useAct((v: { repo: string; id: string }) => call("resources.stop", v));
export const useWakePart = () => useAct((v: { repo: string; id: string }) => call("resources.wake", v));
export const useSleepIdle = () => useAct(() => call("resources.sleep_idle"));
export const useRemoveFolder = () => useAct((v: { repo: string; id: FeatureId }) => call("worktrees.remove", v));
