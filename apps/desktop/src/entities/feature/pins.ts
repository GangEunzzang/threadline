import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function togglePin(ids: FeatureId[], id: FeatureId): FeatureId[] {
  return ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id];
}

export function movePin(ids: FeatureId[], from: number, to: number): FeatureId[] {
  if (from === to || from < 0 || from >= ids.length) return ids;
  const next = [...ids];
  const moved = next.splice(from, 1);
  next.splice(Math.max(0, Math.min(to, next.length)), 0, ...moved);
  return next;
}

/** Pinned features for one repository, saved in this Mac's app data. */
export function usePins(repo: string | undefined) {
  const client = useQueryClient();
  const key = keys.pins(repo ?? "");
  const query = useQuery({ queryKey: key, queryFn: () => call("pins.list", { repo: repo ?? "" }), enabled: !!repo });
  const ids = query.data ?? [];
  const save = useMutation({
    mutationFn: (next: FeatureId[]) => call("pins.set", { repo: repo ?? "", ids: next }),
    onMutate: async (next) => {
      await client.cancelQueries({ queryKey: key });
      const prev = client.getQueryData<FeatureId[]>(key);
      client.setQueryData(key, next);
      return { prev };
    },
    onError: (_e, _next, ctx) => client.setQueryData(key, ctx?.prev),
    onSuccess: (saved) => client.setQueryData(key, saved),
  });
  return {
    ids,
    isPinned: (id: FeatureId) => ids.includes(id),
    toggle: (id: FeatureId) => save.mutate(togglePin(ids, id)),
    move: (from: number, to: number) => save.mutate(movePin(ids, from, to)),
    error: save.error,
    reset: save.reset,
  };
}
