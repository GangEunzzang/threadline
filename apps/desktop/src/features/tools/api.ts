import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type ProcessKind } from "@threadline/api-client";

const procKey = (repo: string, id: FeatureId, kind: ProcessKind) => ["process", repo, id, kind] as const;
const previewKey = (repo: string, id: FeatureId) => ["preview", repo, id] as const;

export function useProcess(repo: string, id: FeatureId, kind: ProcessKind) {
  return useQuery({
    queryKey: procKey(repo, id, kind),
    queryFn: () => call("process.get", { repo, id, kind }),
    refetchInterval: (q) => (q.state.data?.running ? 700 : false),
    refetchIntervalInBackground: true,
  });
}

export function useRunCommand(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (command: string) => call("term.run", { repo, id, command }),
    onSuccess: (view) => {
      client.setQueryData(procKey(repo, id, "terminal"), view);
      void client.invalidateQueries({ queryKey: procKey(repo, id, "terminal") });
    },
  });
}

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

export function useOpenTerminal(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: (resume: boolean) => call("term.open", { repo, id, resume }) });
}
