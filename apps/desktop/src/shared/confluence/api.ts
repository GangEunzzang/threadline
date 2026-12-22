import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ConfluenceConnection, type ConfluencePlace, type ConfluenceView } from "@threadline/api-client";
import { useEffect, useRef } from "react";
import { keys } from "../queryKeys";

export const confluenceKeys = {
  connection: ["confluence", "connection"] as const,
  view: (repo: string) => ["confluence", "view", repo] as const,
  find: (query: string) => ["confluence", "find", query] as const,
  page: (repo: string, path: string) => ["confluence", "page", repo, path] as const,
  file: (repo: string, page: string, id: string) => ["confluence", "file", repo, page, id] as const,
};

export function useConfluenceConnection() {
  return useQuery({ queryKey: confluenceKeys.connection, queryFn: () => call("confluence.connection"), staleTime: 15_000 });
}

/** The repository's Confluence state; asked again every second while a sync runs, and the docs list follows when it ends. */
export function useConfluence(repo: string, enabled = true) {
  const client = useQueryClient();
  const q = useQuery({ queryKey: confluenceKeys.view(repo), queryFn: () => call("confluence.get", { repo }), enabled, refetchOnMount: "always", refetchInterval: (s) => (s.state.data?.syncing ? 1_000 : false) });
  const busy = !!q.data?.syncing;
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !busy) {
      void client.invalidateQueries({ queryKey: keys.docs(repo) });
      void client.invalidateQueries({ queryKey: ["doc", repo] });
      void client.invalidateQueries({ queryKey: ["confluence", "page", repo] });
      void client.invalidateQueries({ queryKey: confluenceKeys.connection });
    }
    was.current = busy;
  }, [busy, client, repo]);
  return q;
}

const SYNC_AFTER_MS = 30 * 60_000;

/** Reads Confluence again when Docs opens and the last read is old, once per visit. Nothing is asked while a problem waits for the person. */
export function useConfluenceAutoSync(repo: string, view: ConfluenceView | undefined) {
  const client = useQueryClient();
  const asked = useRef<string | null>(null);
  useEffect(() => {
    if (!view || asked.current === repo) return;
    const due = view.synced_ms == null || Date.now() - view.synced_ms > SYNC_AFTER_MS;
    if (view.connection.state !== "connected" || view.sources.length === 0 || !due || view.syncing || view.issue) return;
    asked.current = repo;
    void call("confluence.sync", { repo }).then((v) => client.setQueryData(confluenceKeys.view(repo), v), () => undefined);
  }, [repo, view, client]);
}

/** A doc read from Confluence as its document; `version` asks again after a sync brought a newer one. */
export function useConfluencePage(repo: string, path: string | null, version?: number | null) {
  return useQuery({ queryKey: [...confluenceKeys.page(repo, path ?? ""), version ?? null], queryFn: () => call("confluence.page", { repo, path: path ?? "" }), enabled: !!path, retry: false, staleTime: 60_000 });
}

/** An attachment as an address the page can show. It is downloaded once and kept. */
export function useConfluenceFile(repo: string, page: string, id: string | null) {
  return useQuery({ queryKey: confluenceKeys.file(repo, page, id ?? ""), queryFn: () => call("confluence.file", { repo, page, id: id ?? "" }), enabled: !!id, retry: false, staleTime: Infinity, gcTime: 5 * 60_000 });
}

export function useConfluenceFind(query: string, enabled: boolean) {
  return useQuery({ queryKey: confluenceKeys.find(query), queryFn: () => call("confluence.find", { query }), enabled, placeholderData: (prev) => prev, staleTime: 5_000 });
}

export function useConfluenceLink() {
  const client = useQueryClient();
  const put = (c: ConfluenceConnection) => {
    client.setQueryData(confluenceKeys.connection, c);
    void client.invalidateQueries({ queryKey: ["confluence"] });
  };
  return {
    put,
    connect: useMutation({ mutationFn: (v: { site: string; email: string; token: string }) => call("confluence.connect", v), onSuccess: put }),
    register: useMutation({ mutationFn: (v: { id: string; secret: string }) => call("confluence.register", { client_id: v.id, client_secret: v.secret }), onSuccess: put }),
    disconnect: useMutation({ mutationFn: () => call("confluence.disconnect"), onSuccess: put }),
  };
}

export function useConfluenceActions(repo: string) {
  const client = useQueryClient();
  const put = (v: ConfluenceView) => {
    client.setQueryData(confluenceKeys.view(repo), v);
    client.setQueryData(confluenceKeys.connection, v.connection);
  };
  return {
    sources: useMutation({ mutationFn: (sources: ConfluencePlace[]) => call("confluence.sources", { repo, sources }), onSuccess: put }),
    sync: useMutation({ mutationFn: () => call("confluence.sync", { repo }), onSuccess: put }),
  };
}

export function isConfluenceDoc(path: string) {
  return path.startsWith("threadline/confluence/") && path.endsWith(".md");
}
