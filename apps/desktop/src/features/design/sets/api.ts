import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DesignSetsView, type DesignSystemView, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../../shared/queryKeys";
import { type Look, lookKey } from "./remap";

/** The repository's design sets, and the one this feature designs with. */
export function useDesignSets(repo: string, feature: FeatureId) {
  return useQuery({ queryKey: keys.designSets(repo, feature), queryFn: () => call("ds.sets", { repo, feature }), staleTime: 15_000 });
}

/** Each named set in full, by id, as it loads. */
export function useSetViews(repo: string, ids: string[]): Record<string, DesignSystemView | undefined> {
  const unique = [...new Set(ids)];
  const found = useQueries({ queries: unique.map((set) => ({ queryKey: keys.system(repo, set), queryFn: () => call("ds.get", { repo, set }), staleTime: 30_000 })) });
  return Object.fromEntries(unique.map((id, i) => [id, found[i]?.data]));
}

export function useMapToken(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (p: { from: string; to: string; token: string; target: string | null }) => call("ds.set_map", { repo, ...p }),
    onSuccess: (view: DesignSetsView) => {
      client.setQueriesData({ queryKey: ["design-sets", repo] }, (old: DesignSetsView | undefined) => (old ? { ...old, maps: view.maps } : old));
    },
  });
}

export function usePickSet(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (set: string) => call("design.set_pick", { repo, id, set }),
    onSuccess: (view: FeatureView) => {
      client.setQueryData(keys.feature(repo, id), view);
      void client.invalidateQueries({ queryKey: ["design-sets", repo] });
    },
  });
}

/** Every set under every theme it has, in the order the switcher lists them. */
export function looksOf(sets: DesignSetsView | undefined): (Look & { label: string })[] {
  return (sets?.sets ?? []).flatMap((s) => [{ set: s.id, theme: null, label: s.name }, ...s.themes.map((theme) => ({ set: s.id, theme, label: `${s.name} · ${theme}` }))]);
}

/** The pairings saved for showing a design drawn with `from` under `to`. */
export function pairsOf(sets: DesignSetsView | undefined, from: string | null, to: string): Record<string, string> {
  const pairs = sets?.maps.find((m) => m.from === (from ?? "") && m.to === to)?.pairs ?? {};
  return Object.fromEntries(Object.entries(pairs).filter((e): e is [string, string] => typeof e[1] === "string"));
}

export { lookKey };
