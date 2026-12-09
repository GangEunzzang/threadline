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
        prev ? { ...prev, ...(result.result === "saved" ? { body: text, size: new TextEncoder().encode(text).length } : { body: result.body }), version: result.version } : prev,
      );
      void client.invalidateQueries({ queryKey: keys.files(repo, id), predicate: (q) => q.queryKey[3] === "dir" });
    },
  });
}

export function useFileOps(repo: string, id: FeatureId) {
  const client = useQueryClient();
  const refresh = () => {
    void client.invalidateQueries({ queryKey: keys.files(repo, id), predicate: (q) => q.queryKey[3] === "dir" || q.queryKey[3] === "trash" });
    void client.invalidateQueries({ queryKey: ["file-search", repo, id] });
  };
  return {
    create: useMutation({ mutationFn: ({ path, dir }: { path: string; dir: boolean }) => call("files.create", { repo, id, path, dir }), onSuccess: refresh }),
    rename: useMutation({ mutationFn: ({ from, to }: { from: string; to: string }) => call("files.rename", { repo, id, from, to }), onSuccess: refresh }),
    remove: useMutation({ mutationFn: (path: string) => call("files.delete", { repo, id, path }), onSuccess: refresh }),
    restore: useMutation({ mutationFn: (token: string) => call("files.restore", { repo, id, token }), onSuccess: refresh }),
    importFiles: useMutation({ mutationFn: ({ paths, dir }: { paths: string[]; dir: string }) => call("files.import", { repo, id, paths, dir }), onSuccess: refresh }),
  };
}

export function useBaseFile(repo: string, id: FeatureId, path: string, enabled: boolean) {
  return useQuery({ queryKey: [...keys.file(repo, id, path), "base"], queryFn: () => call("files.base", { repo, id, path }), enabled, retry: false, staleTime: 60_000 });
}

export function useTrashed(repo: string, id: FeatureId, enabled: boolean) {
  return useQuery({ queryKey: [...keys.files(repo, id), "trash"], queryFn: () => call("files.trashed", { repo, id }), enabled, refetchInterval: enabled ? 60_000 : false });
}
