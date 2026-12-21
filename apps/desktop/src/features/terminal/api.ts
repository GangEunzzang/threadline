import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type TermLayout } from "@threadline/api-client";

import { keys } from "../../shared/queryKeys";

const layoutKey = keys.termLayout;
const saving = new Map<string, Promise<unknown>>();

export function useTermLayout(repo: string, id: FeatureId) {
  return useQuery({ queryKey: layoutKey(repo, id), queryFn: () => call("term.layout", { repo, id }), staleTime: Infinity });
}

const begun = new WeakMap<TermLayout, Promise<TermLayout>>();

function begin(repo: string, id: FeatureId, layout: TermLayout) {
  const key = `${repo}#${id}`;
  const save = (saving.get(key) ?? Promise.resolve()).catch(() => undefined).then(() => call("term.save", { repo, id, layout }));
  saving.set(key, save);
  save.catch(() => undefined);
  return save;
}

/** Shows the new layout right away and saves it; the save is under way before any pane of it mounts, so panes can wait for it before they start. */
export function useSaveLayout(repo: string, id: FeatureId) {
  const client = useQueryClient();
  const mutation = useMutation({
    mutationFn: (layout: TermLayout) => begun.get(layout) ?? begin(repo, id, layout),
    onError: () => void client.invalidateQueries({ queryKey: layoutKey(repo, id) }),
  });
  const mutate = (layout: TermLayout) => {
    begun.set(layout, begin(repo, id, layout));
    client.setQueryData(layoutKey(repo, id), layout);
    mutation.mutate(layout);
  };
  return { mutate, isPending: mutation.isPending, error: mutation.error, reset: mutation.reset };
}

export function usePreviewLayout(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return (layout: TermLayout) => client.setQueryData(layoutKey(repo, id), layout);
}

export async function attach(repo: string, id: FeatureId, pane: string, cols: number, rows: number, restart = false) {
  await saving.get(`${repo}#${id}`)?.catch(() => undefined);
  return call("term.attach", { repo, id, pane, cols, rows, restart });
}

export function resize(repo: string, pane: string, cols: number, rows: number) {
  return call("term.resize", { repo, pane, cols, rows }).catch(() => undefined);
}

export function useOpenTerminalApp(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: (resume: boolean) => call("term.open", { repo, id, resume }) });
}
