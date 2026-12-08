import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useLibrary(repo: string) {
  return useQuery({ queryKey: keys.library(repo), queryFn: () => call("designs.library", { repo }) });
}

export function useVersionHtml(repo: string, feature: FeatureId, path: string) {
  return useQuery({ queryKey: keys.designFile(repo, feature, path, 0), queryFn: () => call("design.file", { repo, id: feature, path }), staleTime: Infinity });
}

export function useLastCapture(repo: string, screen: string) {
  return useQuery({ queryKey: keys.capture(repo, screen), queryFn: () => call("designs.last_capture", { repo, screen }) });
}

export function useCapture(repo: string, screen: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (url: string) => call("designs.capture", { repo, screen, url }),
    onSuccess: (capture) => client.setQueryData(keys.capture(repo, screen), capture),
  });
}
