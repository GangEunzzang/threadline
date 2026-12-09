import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type BrowserView, type FeatureId, type ProcessKind, type RunEnvView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

const procKey = (repo: string, id: FeatureId, kind: ProcessKind) => ["process", repo, id, kind] as const;
const previewKey = (repo: string, id: FeatureId) => ["preview", repo, id] as const;

export function useStopProcess(repo: string, id: FeatureId, kind: ProcessKind) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("process.stop", { repo, id, kind }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: procKey(repo, id, kind) });
      void client.invalidateQueries({ queryKey: previewKey(repo, id) });
    },
  });
}

export function usePreview(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: previewKey(repo, id),
    queryFn: () => call("preview.get", { repo, id }),
    refetchInterval: (q) => (q.state.data?.process?.running ? (q.state.data.ready ? 3000 : 700) : false),
    refetchIntervalInBackground: true,
  });
}

export function useStartPreview(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("preview.start", { repo, id }),
    onSuccess: (view) => {
      client.setQueryData(previewKey(repo, id), view);
      void client.invalidateQueries({ queryKey: previewKey(repo, id) });
    },
  });
}

const browserKey = (repo: string) => ["browser", repo] as const;

export function useBrowser(repo: string) {
  return useQuery({ queryKey: browserKey(repo), queryFn: () => call("browser.get", { repo }) });
}

/** Any change to the profiles; the preview reloads at the new profile's address. */
export function useBrowserChange(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (f: () => Promise<BrowserView>) => f(),
    onSuccess: (view) => {
      client.setQueryData(browserKey(repo), view);
      void client.invalidateQueries({ queryKey: previewKey(repo, id) });
    },
  });
}

export function useImportCookies(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: { profile: string; source: string; domain: string; from_profile?: string }) => call("browser.import", { repo, ...a }),
    onSuccess: () => void client.invalidateQueries({ queryKey: browserKey(repo) }),
  });
}

const envKey = (repo: string, id: FeatureId) => ["env", repo, id] as const;

export function useFeatureEnv(repo: string, id: FeatureId, enabled: boolean) {
  return useQuery({ queryKey: envKey(repo, id), queryFn: () => call("env.get", { repo, id }), enabled });
}

export function useFeatureFiles(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (files: string[] | null) => call("env.files", files ? { repo, id, files } : { repo, id }),
    onSuccess: (view: RunEnvView) => client.setQueryData(envKey(repo, id), view),
  });
}

export function useSendToAgent(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (text: string) => call("message.send", { repo, id, text, agent: null, allow_commands: true, attachments: [] }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}
