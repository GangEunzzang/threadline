import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type NotionConnection, type NotionPlace, type NotionResolve, type NotionView, type PublishKind } from "@threadline/api-client";
import { useEffect, useRef } from "react";
import { keys } from "../queryKeys";

export const notionKeys = {
  connection: ["notion", "connection"] as const,
  view: (repo: string) => ["notion", "view", repo] as const,
  search: (query: string) => ["notion", "search", query] as const,
  plan: (repo: string, paths: string[] | null) => ["notion", "plan", repo, paths] as const,
  diff: (repo: string, path: string) => ["notion", "diff", repo, path] as const,
  page: (repo: string, path: string) => ["notion", "page", repo, path] as const,
  database: (repo: string, id: string) => ["notion", "database", repo, id] as const,
};

export function useNotionConnection() {
  return useQuery({ queryKey: notionKeys.connection, queryFn: () => call("notion.connection"), staleTime: 15_000 });
}

/** The repository's Notion state; asked again every second while a sync or publish runs, and the docs list follows when one ends. */
export function useNotion(repo: string, enabled = true) {
  const client = useQueryClient();
  const q = useQuery({ queryKey: notionKeys.view(repo), queryFn: () => call("notion.get", { repo }), enabled, refetchOnMount: "always", refetchInterval: (s) => (s.state.data?.syncing || s.state.data?.publishing || s.state.data?.pushing || s.state.data?.docs.some((d) => d.pending_ms != null && d.state !== "changed_in_notion") ? 1_000 : false) });
  const busy = !!(q.data?.syncing || q.data?.publishing || q.data?.pushing);
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !busy) {
      void client.invalidateQueries({ queryKey: keys.docs(repo) });
      void client.invalidateQueries({ queryKey: ["doc", repo] });
      void client.invalidateQueries({ queryKey: ["notion", "page", repo] });
      void client.invalidateQueries({ queryKey: ["notion", "database", repo] });
      void client.invalidateQueries({ queryKey: notionKeys.connection });
    }
    was.current = busy;
  }, [busy, client, repo]);
  return q;
}

/** How old the last read may be before opening Docs reads Notion again. */
const SYNC_AFTER_MS = 30 * 60_000;

/** Reads Notion again when Docs opens and the last read is old or stopped short, once per visit. Nothing is read that wasn't picked. */
export function useNotionAutoSync(repo: string, view: NotionView | undefined) {
  const client = useQueryClient();
  const asked = useRef<string | null>(null);
  useEffect(() => {
    if (!view || asked.current === repo) return;
    const uses = view.sources.length > 0 || view.published.length > 0;
    // A sync that stopped is tried again on the next visit; only a problem the person has to fix first (connecting again) is waited on.
    const waits = view.issue?.kind === "revoked" || view.issue?.kind === "not_connected";
    const due = view.synced_ms == null || Date.now() - view.synced_ms > SYNC_AFTER_MS || !!view.issue;
    if (view.connection.state !== "connected" || !uses || !due || view.syncing || view.publishing || waits) return;
    asked.current = repo;
    void call("notion.sync", { repo }).then((v) => client.setQueryData(notionKeys.view(repo), v), () => undefined);
  }, [repo, view, client]);
}

/** Everything shared with the integration as a tree, asked afresh each time the chooser opens. */
export function useNotionShared(repo: string) {
  return useQuery({ queryKey: ["notion", "shared", repo], queryFn: () => call("notion.shared", { repo }), gcTime: 0, staleTime: 0, retry: false });
}

/** A doc read from Notion as its blocks; `version` (when it was last read) asks again after a sync brought a newer one. The page stays on screen while its newer version is fetched. */
export function useNotionPage(repo: string, path: string | null, version?: string | number | null) {
  const q = useQuery({ queryKey: [...notionKeys.page(repo, path ?? ""), version ?? null], queryFn: () => call("notion.page", { repo, path: path ?? "" }), enabled: !!path, retry: false, staleTime: 60_000, placeholderData: (prev) => prev });
  return { ...q, data: q.data && q.data.path === path ? q.data : undefined };
}

export function useNotionDatabase(repo: string, id: string | null, version?: number | null) {
  return useQuery({ queryKey: [...notionKeys.database(repo, id ?? ""), version ?? null], queryFn: () => call("notion.database", { repo, id: id ?? "" }), enabled: !!id, retry: false, staleTime: 60_000 });
}

export function useNotionSearch(query: string, enabled: boolean) {
  return useQuery({ queryKey: notionKeys.search(query), queryFn: () => call("notion.search", { query }), enabled, placeholderData: (prev) => prev, staleTime: 5_000 });
}

export function useNotionLink() {
  const client = useQueryClient();
  const put = (c: NotionConnection) => {
    client.setQueryData(notionKeys.connection, c);
    void client.invalidateQueries({ queryKey: ["notion"] });
  };
  return {
    put,
    connect: useMutation({ mutationFn: (token: string) => call("notion.connect", { token }), onSuccess: put }),
    register: useMutation({ mutationFn: (v: { id: string; secret: string }) => call("notion.register", { client_id: v.id, client_secret: v.secret }), onSuccess: put }),
    disconnect: useMutation({ mutationFn: () => call("notion.disconnect"), onSuccess: put }),
    recount: useMutation({ mutationFn: () => call("notion.recount"), onSuccess: put }),
  };
}

export function useNotionActions(repo: string) {
  const client = useQueryClient();
  const put = (v: NotionView) => {
    client.setQueryData(notionKeys.view(repo), v);
    client.setQueryData(notionKeys.connection, v.connection);
  };
  const docsToo = (v: NotionView) => {
    put(v);
    void client.invalidateQueries({ queryKey: keys.docs(repo) });
    void client.invalidateQueries({ queryKey: ["doc", repo] });
  };
  return {
    sources: useMutation({ mutationFn: (sources: NotionPlace[]) => call("notion.sources", { repo, sources }), onSuccess: put }),
    // Asked for by hand, a sync walks every page again: a page added below one doesn't always move that page's edit time.
    sync: useMutation({ mutationFn: () => call("notion.sync", { repo, full: true }), onSuccess: put }),
    pick: useMutation({ mutationFn: (ids: string[]) => call("notion.pick", { repo, ids }), onSuccess: docsToo }),
    push: useMutation({ mutationFn: () => call("notion.push", { repo }), onSuccess: put }),
    settings: useMutation({ mutationFn: (v: { in_repo?: boolean; keep_in_sync?: boolean }) => call("notion.settings", { repo, ...v }), onSuccess: docsToo }),
    kind: useMutation({ mutationFn: (v: { kind: PublishKind; on: boolean; place?: NotionPlace }) => call("notion.kind", { repo, ...v }), onSuccess: put }),
    publish: useMutation({ mutationFn: (paths: string[]) => call("notion.publish", { repo, paths, confirm: true }), onSuccess: put }),
    resolve: useMutation({ mutationFn: (v: { path: string; how: NotionResolve }) => call("notion.resolve", { repo, ...v }), onSuccess: docsToo }),
    link: useMutation({ mutationFn: (v: { path: string; page: string }) => call("notion.link", { repo, ...v }), onSuccess: put }),
    unlink: useMutation({ mutationFn: (path: string) => call("notion.unlink", { repo, path }), onSuccess: put }),
  };
}

export function isNotionDoc(path: string) {
  return path.startsWith("threadline/notion/") && path.endsWith(".md");
}
