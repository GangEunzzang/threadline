import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { useMemo } from "react";
import { keys } from "../../shared/queryKeys";
import { buildIa, mapScreens, type Filed } from "./model";

export const mapKey = (repo: string) => ["map", repo] as const;

export function useMapView(repo: string) {
  return useQuery({ queryKey: mapKey(repo), queryFn: () => call("map.get", { repo }), staleTime: 5_000 });
}

/** The one tree (area → screen → feature) with every feature, design and doc filed under it. */
export function useIa(repo: string) {
  const map = useMapView(repo);
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }) });
  const library = useQuery({ queryKey: keys.library(repo), queryFn: () => call("designs.library", { repo }) });
  const docs = useQuery({ queryKey: keys.docs(repo), queryFn: () => call("docs.get", { repo }) });
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const filed: Filed = setup.data?.config.filed ?? {};
  const ia = useMemo(
    () => buildIa({ map: map.data, features: features.data ?? [], library: library.data ?? [], docs: docs.data?.docs ?? [], filed }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- filed comes from setup.data
    [map.data, features.data, library.data, docs.data, setup.data],
  );
  const parts = [map, features, library, docs];
  return {
    ia,
    map: map.data,
    features: features.data ?? [],
    loading: parts.some((q) => q.isPending),
    error: parts.find((q) => q.error)?.error ?? null,
  };
}

/** Files an artifact the tree couldn't place: a feature, `design:<screen>` or `doc:<path>`, under `screen:<id>` or `kind:<kind>`. */
export function useFileUnder(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async ({ key, place }: { key: string; place: string }) => {
      const setup = await client.fetchQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }) });
      const config = { ...setup.config, filed: { ...setup.config.filed, [key]: place } };
      return call("config.save", { repo, config });
    },
    onSuccess: (report) => client.setQueryData(keys.setup(repo), report),
  });
}

/** The map screens a feature works on, with their latest run. Stays the seam for the feature's before/after on the map. */
export function useFeatureScreens(repo: string, id: FeatureId) {
  const { ia, map } = useIa(repo);
  const refs = mapScreens(map?.map);
  return ia.screensOf(id).map((sid) => ({ ...refs.find((r) => r.id === sid)!, view: map?.screens.find((s) => s.id === sid) ?? null }));
}
