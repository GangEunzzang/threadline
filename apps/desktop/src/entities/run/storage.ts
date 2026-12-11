import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type MapRun, type StorageSettings, type StorageView } from "@threadline/api-client";

export const KEEP_VIDEO_CHOICES = [1, 2, 3, 5, 10] as const;
export const CAP_CHOICES_MB = [250, 500, 1024, 2048, 5120, 10240] as const;

export function size(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  if (bytes >= 1024 ** 2) return `${Math.round(bytes / 1024 ** 2)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

/** The choices to offer, with the saved value among them even when it isn't a preset. */
export function withCurrent<T extends number>(choices: readonly T[], current: number): number[] {
  return [...new Set([...choices, current])].sort((a, b) => a - b);
}

/** How full the repository's run storage is against its cap, from 0 to 100. */
export function used(view: StorageView): number {
  const cap = view.settings.cap_mb * 1024 ** 2;
  return cap > 0 ? Math.min(100, Math.round((view.total_bytes / cap) * 100)) : 0;
}

const key = (repo: string) => ["map-storage", repo];

export function useStorage(repo: string, refresh = false) {
  return useQuery({ queryKey: key(repo), queryFn: () => call("map.storage", { repo }), refetchInterval: refresh ? 10_000 : false });
}

export function useSetStorageSettings(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (settings: StorageSettings) => call("map.set_storage_settings", { repo, settings }),
    onSuccess: (v) => {
      client.setQueryData(key(repo), v);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo] });
    },
  });
}

export function useCleanStorage(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async () => {
      const before = client.getQueryData<StorageView>(key(repo))?.total_bytes ?? null;
      const after = await call("map.clean_storage", { repo });
      return { view: after, freed: before === null ? null : Math.max(0, before - after.total_bytes) };
    },
    onSuccess: ({ view }) => {
      client.setQueryData(key(repo), view);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo] });
    },
  });
}

export function usePinRun(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ run, pinned }: { run: MapRun; pinned: boolean }) => call("map.pin_run", { repo, run: run.id, pinned }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ["mapRuns", repo] });
      void client.invalidateQueries({ queryKey: key(repo) });
    },
  });
}
