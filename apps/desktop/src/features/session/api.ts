import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { call, type CommitStatus, type FeatureId, type LineNote, type FeatureView, type SpecSuggestion, type VariantTarget } from "@threadline/api-client";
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

export function useSendConflicts(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (files: string[]) => call("branch.send_conflicts", { repo, id, files }));
}

export function useFileKinds(repo: string, feature: FeatureView) {
  return useQuery({
    queryKey: ["file-kinds", repo, feature.id, feature.updated_ms],
    queryFn: () => call("feature.kinds", { repo, id: feature.id }),
    enabled: !!feature.last_run,
    staleTime: Infinity,
  });
}

const commitKey = (repo: string, id: FeatureId) => ["commit-status", repo, id] as const;

export function useCommitStatus(repo: string, feature: FeatureView) {
  return useQuery({
    queryKey: [...commitKey(repo, feature.id), feature.updated_ms],
    queryFn: () => call("commit.status", { repo, id: feature.id }),
    enabled: !!feature.last_run,
    refetchOnWindowFocus: true,
    retry: false,
  });
}

export function useCommitAction<T>(repo: string, feature: FeatureView, fn: (arg: T) => Promise<CommitStatus>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: (status) => {
      client.setQueryData([...commitKey(repo, feature.id), feature.updated_ms], status);
      void client.invalidateQueries({ queryKey: ["commit-diff", repo, feature.id] });
    },
  });
}

export function useCommitDiff(repo: string, id: FeatureId, path: string, staged: boolean, enabled: boolean) {
  return useQuery({
    queryKey: ["commit-diff", repo, id, path, staged],
    queryFn: () => call("commit.diff", { repo, id, path, staged }),
    enabled,
    retry: false,
  });
}

const pointKey = (repo: string, id: FeatureId) => ["review-point", repo, id] as const;

export function useReviewPoint(repo: string, feature: FeatureView) {
  return useQuery({ queryKey: pointKey(repo, feature.id), queryFn: () => call("review.point", { repo, id: feature.id }), enabled: !!feature.last_run });
}

export function useMarkReviewed(repo: string, feature: FeatureView) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("review.mark", { repo, id: feature.id }),
    onSuccess: (point) => client.setQueryData(pointKey(repo, feature.id), point),
  });
}

export function useFilesSince(repo: string, feature: FeatureView, since: string | null) {
  return useQuery({
    queryKey: ["review-files", repo, feature.id, since, feature.updated_ms],
    queryFn: () => call("review.files", { repo, id: feature.id, since: since ?? "" }),
    enabled: !!since,
    refetchOnWindowFocus: true,
    retry: false,
  });
}

/** What the agent noted on lines in its latest run that left notes. */
export function useAgentNotes(repo: string, id: FeatureId): LineNote[] {
  const thread = useThread(repo, id);
  return useMemo(() => {
    for (const e of [...(thread.data ?? [])].reverse()) if (e.kind.type === "line_notes") return e.kind.notes;
    return [];
  }, [thread.data]);
}

export function useImage(repo: string, id: FeatureId, path: string, old: boolean, since: string | null, version: number) {
  return useQuery({
    queryKey: ["image", repo, id, path, old, since, version],
    queryFn: () => call("feature.image", { repo, id, path, old, since: since ?? undefined }),
    staleTime: Infinity,
    retry: false,
  });
}

export function useAllowTool(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ rule, always, allowCommands }: { rule: string; always: boolean; allowCommands: boolean }) =>
    call("tools.allow", { repo, id, rule, always, allow_commands: allowCommands }),
  );
}
