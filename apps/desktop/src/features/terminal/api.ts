import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type TermLayout } from "@threadline/api-client";

const layoutKey = (repo: string, id: FeatureId) => ["term-layout", repo, id] as const;
const saving = new Map<string, Promise<unknown>>();

export function useTermLayout(repo: string, id: FeatureId) {
  return useQuery({ queryKey: layoutKey(repo, id), queryFn: () => call("term.layout", { repo, id }), staleTime: Infinity });
}

/** Shows the new layout right away and saves it; panes wait for the save before they start. */
export function useSaveLayout(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (layout: TermLayout) => {
      const key = `${repo}#${id}`;
      const save = (saving.get(key) ?? Promise.resolve())
        .catch(() => undefined)
        .then(() => call("term.save", { repo, id, layout }));
      saving.set(key, save);
      return save;
    },
    onMutate: (layout) => client.setQueryData(layoutKey(repo, id), layout),
    onError: () => void client.invalidateQueries({ queryKey: layoutKey(repo, id) }),
  });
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
