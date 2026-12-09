import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView, type SpecSuggestion, type VariantTarget } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useFeature(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.feature(repo, id), queryFn: () => call("feature.get", { repo, id }) });
}

export function useThread(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.thread(repo, id), queryFn: () => call("feature.thread", { repo, id }), staleTime: Infinity });
}

export function useSend(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ text, agent, allowCommands, attachments = [], target }: { text: string; agent?: string | null; allowCommands: boolean; attachments?: string[]; target?: VariantTarget }) =>
      call("message.send", { repo, id, text, agent: agent ?? null, allow_commands: allowCommands, attachments, target }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useStop(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: () => call("run.stop", { repo, id }) });
}

export function useCancelResume(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("run.cancel_resume", { repo, id }));
}

function useFeatureMutation<T>(repo: string, id: FeatureId, fn: (arg: T) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: fn, onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view) });
}

export function useAsk(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (question: string) => call("spec.ask", { repo, id, question }));
}

export function useCancelQueued(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (seq: number) => call("message.cancel", { repo, id, seq }));
}

export function useAddToSpec(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (suggestion: SpecSuggestion) => call("spec.add", { repo, id, suggestion }));
}

export function useSendQueued(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("message.send_queued", { repo, id }));
}

export function useRewindPreview(repo: string, id: FeatureId, seq: number) {
  return useQuery({ queryKey: ["rewind-preview", repo, id, seq], queryFn: () => call("session.rewind_preview", { repo, id, seq }), staleTime: 0 });
}

export function useRewind(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ seq, chat, files }: { seq: number; chat: boolean; files: boolean }) => call("session.rewind", { repo, id, seq, chat, files }));
}

export function useUndoRewind(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("session.undo_rewind", { repo, id }));
}

export function useFork(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (seq: number) => call("session.fork", { repo, id, seq }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.features(repo) });
      void client.invalidateQueries({ queryKey: keys.feature(repo, id) });
    }

  });
}

export function useBranchStatus(repo: string, feature: FeatureView) {
  const has = !!feature.last_run;
  return useQuery({
    queryKey: ["branch-status", repo, feature.id, feature.last_run?.base ?? ""],
    queryFn: () => call("branch.status", { repo, id: feature.id }),
    enabled: has,
    refetchInterval: 120_000,
    refetchOnWindowFocus: true,
    retry: false,
  });
}

export function useUpdateBranch(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("branch.update", { repo, id }),
    onSuccess: (r) => {
      client.setQueryData(keys.feature(repo, id), r.feature);
      void client.invalidateQueries({ queryKey: ["branch-status", repo, id] });
    },
  });
}

export function useStopTask(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: (task: string) => call("task.stop", { repo, id, task }) });
}

export function useSendConflicts(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (files: string[]) => call("branch.send_conflicts", { repo, id, files }));
}

export function useAllowTool(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ rule, always, allowCommands }: { rule: string; always: boolean; allowCommands: boolean }) =>
    call("tools.allow", { repo, id, rule, always, allow_commands: allowCommands }),
  );
}
