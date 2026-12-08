import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

function useFeatureMutation<T>(repo: string, id: FeatureId, fn: (arg: T) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: fn, onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view) });
}

export function useStartDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (brief: string) => call("design.start", { repo, id, brief, allow_commands: true }));
}

export function useApproveDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ round, key }: { round: number; key: string }) => call("design.approve", { repo, id, round, key }));
}

export function useSkipDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("design.skip", { repo, id }));
}

export function useLiveVariants(repo: string, id: FeatureId, round: number, running: boolean) {
  return useQuery({
    queryKey: keys.designVariants(repo, id, round),
    queryFn: () => call("design.variants", { repo, id, round }),
    enabled: running,
    refetchInterval: running ? 1500 : false,
  });
}

export function useDesignHtml(repo: string, id: FeatureId, path: string, version: number) {
  return useQuery({
    queryKey: keys.designFile(repo, id, path, version),
    queryFn: () => call("design.file", { repo, id, path }),
    staleTime: Infinity,
  });
}

export function useImportDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const image = await open({ title: "Add your own design", filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }] });
    if (typeof image !== "string") throw new Error("No image picked.");
    return call("design.import", { repo, id, image });
  });
}
