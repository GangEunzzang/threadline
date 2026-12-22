import { useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { call, type LinearDraft, type LinearIssue, type LinearPatch, type LinearView } from "@threadline/api-client";
import { useCallback, useEffect, useMemo } from "react";
import { create } from "zustand";
import { keys } from "../../shared/queryKeys";
import { overlay, push, settle, type Pending } from "./model";

export type Failure = { id: number; kind: "save" | "create"; key: string; message: string; retry: () => void };

type Store = {
  pending: Pending;
  seq: number;
  failure: Failure | null;
  begin: (id: string, patch: LinearPatch) => number;
  end: (id: string, token: number) => void;
  fail: (f: Omit<Failure, "id">) => void;
  dismiss: () => void;
};

/** Edits on their way to Linear, and the last one Linear refused. */
export const useEdits = create<Store>((set, get) => ({
  pending: {},
  seq: 0,
  failure: null,
  begin: (id, patch) => {
    const token = get().seq + 1;
    set((s) => ({ seq: token, pending: push(s.pending, id, token, patch) }));
    return token;
  },
  end: (id, token) => set((s) => ({ pending: settle(s.pending, id, token) })),
  fail: (f) => set((s) => ({ seq: s.seq + 1, failure: { ...f, id: s.seq + 1 } })),
  dismiss: () => set({ failure: null }),
}));

const SYNC_EVERY_MS = 30_000;

function put(client: QueryClient, repo: string, issue: LinearIssue) {
  client.setQueryData<LinearView>(keys.linear(repo), (v) => (v ? { ...v, issues: v.issues.some((i) => i.id === issue.id) ? v.issues.map((i) => (i.id === issue.id ? issue : i)) : [issue, ...v.issues] } : v));
}

/** Linear for a repository: painted from what is kept on this Mac, then kept fresh in small reads while the window is in front. */
export function useLinear(repo: string) {
  const client = useQueryClient();
  const pending = useEdits((s) => s.pending);
  const query = useQuery({
    queryKey: keys.linear(repo),
    queryFn: () => call("linear.get", { repo }),
    refetchInterval: (q) => (q.state.data?.syncing ? 1200 : 10_000),
  });
  const sync = useCallback(
    (force = false) =>
      call("linear.sync", { repo, force }).then(
        (v) => client.setQueryData(keys.linear(repo), v),
        () => undefined,
      ),
    [client, repo],
  );
  useEffect(() => {
    const tick = () => {
      if (document.visibilityState === "visible") void sync();
    };
    tick();
    const timer = setInterval(tick, SYNC_EVERY_MS);
    window.addEventListener("focus", tick);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", tick);
    };
  }, [sync]);
  const view = useMemo(() => (query.data ? overlay(query.data, pending) : undefined), [query.data, pending]);
  return { view, loading: query.isPending, error: query.error, sync, set: (v: LinearView) => client.setQueryData(keys.linear(repo), v) };
}

/** Changes an issue: shown at once, sent to Linear, and undone with a message when Linear refuses. */
export function useIssueEdit(repo: string) {
  const client = useQueryClient();
  return useCallback(
    function edit(issue: LinearIssue, patch: LinearPatch): Promise<boolean> {
      const store = useEdits.getState();
      const token = store.begin(issue.id, patch);
      return call("linear.update", { id: issue.id, patch }).then(
        (saved) => {
          put(client, repo, saved);
          useEdits.getState().end(issue.id, token);
          void client.invalidateQueries({ queryKey: keys.linearIssue(issue.id) });
          return true;
        },
        (e: Error) => {
          useEdits.getState().end(issue.id, token);
          useEdits.getState().fail({ kind: "save", key: issue.key, message: e.message, retry: () => void edit(issue, patch) });
          return false;
        },
      );
    },
    [client, repo],
  );
}

export function useIssueCreate(repo: string) {
  const client = useQueryClient();
  return useCallback(
    (draft: LinearDraft) =>
      call("linear.create", { draft }).then((issue) => {
        put(client, repo, issue);
        return issue;
      }),
    [client, repo],
  );
}

export function useIssuePage(id: string) {
  return useQuery({ queryKey: keys.linearIssue(id), queryFn: () => call("linear.issue", { id }), staleTime: 15_000 });
}
