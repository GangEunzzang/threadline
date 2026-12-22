import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DesignSystemView, type SetChanged, type SetFrom, type TokenValue } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

/** One design set in full; the repository's default when none is named. */
export function useSystem(repo: string, set?: string | null) {
  return useQuery({ queryKey: keys.system(repo, set), queryFn: () => call("ds.get", set ? { repo, set } : { repo }) });
}

/** The repository's design sets, and for a feature the one it designs with. */
export function useSets(repo: string, feature?: string | null) {
  return useQuery({ queryKey: keys.designSets(repo, feature), queryFn: () => call("ds.sets", feature ? { repo, feature } : { repo }), staleTime: 15_000 });
}

export function usePresets() {
  return useQuery({ queryKey: keys.presets, queryFn: () => call("ds.presets"), staleTime: Infinity });
}

function useRefresh(repo: string) {
  const client = useQueryClient();
  return () => {
    void client.invalidateQueries({ queryKey: ["system", repo] });
    void client.invalidateQueries({ queryKey: ["design-sets", repo] });
    void client.invalidateQueries({ queryKey: keys.setup(repo) });
  };
}

function useSetChange<T>(repo: string, fn: (arg: T) => Promise<SetChanged>) {
  const client = useQueryClient();
  const refresh = useRefresh(repo);
  return useMutation({
    mutationFn: fn,
    onSuccess: (changed) => {
      client.setQueryData(keys.designSets(repo), changed.sets);
      refresh();
    },
  });
}

function useSetView<T>(repo: string, fn: (arg: T) => Promise<DesignSystemView>) {
  const client = useQueryClient();
  const refresh = useRefresh(repo);
  return useMutation({
    mutationFn: fn,
    onSuccess: (view) => {
      client.setQueryData(keys.system(repo, view.id), view);
      refresh();
    },
  });
}

export function useCreateSet(repo: string) {
  return useSetChange(repo, ({ name, from }: { name: string; from: SetFrom }) => call("ds.set_create", { repo, name, from }));
}

export function useRenameSet(repo: string) {
  return useSetChange(repo, ({ set, name }: { set: string; name: string }) => call("ds.set_rename", { repo, set, name }));
}

export function useDeleteSet(repo: string) {
  return useSetChange(repo, (set: string) => call("ds.set_delete", { repo, set }));
}

export function useDefaultSet(repo: string) {
  return useSetChange(repo, (set: string) => call("ds.set_default", { repo, set }));
}

export function useSetApp(repo: string) {
  return useSetChange(repo, ({ set, app }: { set: string; app: string | null }) => call("ds.set_app", { repo, set, app }));
}

export function useSetNotes(repo: string) {
  return useSetView(repo, ({ set, notes }: { set: string; notes: string }) => call("ds.set_notes", { repo, set, notes }));
}

export function useSaveTokens(repo: string) {
  return useSetView(repo, ({ set, theme, tokens }: { set: string; theme: string | null; tokens: TokenValue[] }) => call("ds.set_save", { repo, set, theme, tokens }));
}

export function useExportSet(repo: string) {
  return useMutation({ mutationFn: ({ set, file }: { set: string; file: string }) => call("ds.set_export", { repo, set, file }) });
}

export function useFixOffSystem(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("ds.fix", { repo }),
    onSuccess: () => void client.invalidateQueries({ queryKey: keys.features(repo) }),
  });
}
