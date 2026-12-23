import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type MergeStyle, type PrDraft, type PrStatus, type PrThreads, type Reaction, type ShipMethod } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useShipOptions(repo: string, id: FeatureId, version: number, enabled: boolean) {
  return useQuery({
    queryKey: keys.shipOptions(repo, id, version),
    queryFn: () => call("ship.options", { repo, id }),
    enabled,
    // The feature moves while Ship is open, as when a screen check ends: an open confirm and a typed title stay.
    placeholderData: keepPreviousData,
    refetchOnWindowFocus: true,
  });
}

export function useShip(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ method, text, draft, allow }: { method: ShipMethod; text?: PrDraft; draft?: boolean; allow?: string[] }) => call("ship.run", { repo, id, method, text: text ?? null, draft, allow_rules: allow }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useDraft(repo: string, id: FeatureId, version: number, enabled: boolean) {
  return useQuery({ queryKey: ["pr-draft", repo, id, version], queryFn: () => call("ship.draft", { repo, id }), enabled, staleTime: Infinity, placeholderData: keepPreviousData });
}

export function usePrStatus(repo: string, id: FeatureId, url: string | null) {
  return useQuery({
    queryKey: ["pr-status", repo, id, url],
    queryFn: () => call("pr.status", { repo, id }),
    enabled: !!url,
    refetchInterval: (q) => (q.state.data?.checks.some((c) => c.state === "pending") ? 20_000 : 60_000),
  });
}

export function usePrFeedback(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("pr.feedback", { repo, id }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useThreadEvents(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.thread(repo, id), queryFn: () => call("feature.thread", { repo, id }), staleTime: Infinity });
}

type PrAction = { kind: "merge"; method: MergeStyle; auto: boolean } | { kind: "auto_off" } | { kind: "ready" };

export function usePrAction(repo: string, id: FeatureId, url: string | null) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: PrAction) =>
      a.kind === "merge" ? call("pr.merge", { repo, id, method: a.method, auto: a.auto }) : a.kind === "ready" ? call("pr.ready", { repo, id }) : call("pr.auto_off", { repo, id }),
    onSuccess: (status: PrStatus) => {
      client.setQueryData(["pr-status", repo, id, url], status);
      void client.invalidateQueries({ queryKey: keys.feature(repo, id) });
    },
  });
}

export function useStack(repo: string, id: FeatureId, version: number) {
  return useQuery({ queryKey: ["stack", repo, id, version], queryFn: () => call("feature.stack", { repo, id }), staleTime: 30_000 });
}

export function usePrThreads(repo: string, id: FeatureId, url: string | null) {
  return useQuery({ queryKey: ["pr-threads", repo, id, url], queryFn: () => call("pr.threads", { repo, id }), enabled: !!url, refetchInterval: 120_000, retry: false });
}

export type ThreadAction =
  | { kind: "reply"; thread: string | null; body: string }
  | { kind: "resolve"; thread: string; resolved: boolean }
  | { kind: "react"; comment: string; reaction: Reaction; on: boolean };

export function useThreadAction(repo: string, id: FeatureId, url: string | null) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: ThreadAction) =>
      a.kind === "reply"
        ? call("pr.reply", { repo, id, thread: a.thread, body: a.body })
        : a.kind === "resolve"
          ? call("pr.resolve", { repo, id, thread: a.thread, resolved: a.resolved })
          : call("pr.react", { repo, id, comment: a.comment, reaction: a.reaction, on: a.on }),
    onSuccess: (threads: PrThreads) => client.setQueryData(["pr-threads", repo, id, url], threads),
  });
}

export function useThreadToAgent(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (thread: string) => call("pr.thread_to_agent", { repo, id, thread }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

export function useDraftReply(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ thread, stop }: { thread: string; stop?: boolean }) => call(stop ? "pr.draft_reply_stop" : "pr.draft_reply", { repo, id, thread }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view),
  });
}

const METHOD_KEY = "threadline.merge-method";

/** The merge method last used in this repository, kept on this Mac. */
export function savedMethod(repo: string): MergeStyle | null {
  try {
    const all = JSON.parse(localStorage.getItem(METHOD_KEY) ?? "{}") as Record<string, MergeStyle>;
    return all[repo] ?? null;
  } catch {
    return null;
  }
}

export function saveMethod(repo: string, method: MergeStyle) {
  try {
    const all = JSON.parse(localStorage.getItem(METHOD_KEY) ?? "{}") as Record<string, MergeStyle>;
    localStorage.setItem(METHOD_KEY, JSON.stringify({ ...all, [repo]: method }));
  } catch {
    return;
  }
}
