import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FileContent } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useFileDir(repo: string, id: FeatureId, dir: string) {
  return useQuery({
    queryKey: keys.fileDir(repo, id, dir),
    queryFn: () => call("files.list", { repo, id, dir }),
    refetchOnWindowFocus: true,
    placeholderData: (prev) => prev,
  });
}

export function useFile(repo: string, id: FeatureId, path: string) {
  return useQuery({ queryKey: keys.file(repo, id, path), queryFn: () => call("files.read", { repo, id, path }), refetchOnWindowFocus: true, retry: false });
}

export function useFileSearch(repo: string, id: FeatureId, query: string) {
  return useQuery({
    queryKey: keys.fileSearch(repo, id, query),
    queryFn: () => call("files.search", { repo, id, query, limit: 60 }),
    placeholderData: (prev) => prev,
    staleTime: 2000,
  });
}

export function useSaveFile(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ path, text, version }: { path: string; text: string; version: string }) => call("files.write", { repo, id, path, text, version }),
    onSuccess: (result, { path, text }) => {
      client.setQueryData<FileContent>(keys.file(repo, id, path), (prev) =>
        prev ? { ...prev, body: result.result === "saved" ? text : result.body, version: result.version } : prev,
      );
      void client.invalidateQueries({ queryKey: keys.files(repo, id), predicate: (q) => q.queryKey[3] === "dir" });
    },
  });
}
