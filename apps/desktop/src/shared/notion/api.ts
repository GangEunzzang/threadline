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
};

export function useNotionConnection() {
  return useQuery({ queryKey: notionKeys.connection, queryFn: () => call("notion.connection"), staleTime: 15_000 });
}

/** The repository's Notion state; asked again every second while a sync or publish runs, and the docs list follows when one ends. */
export function useNotion(repo: string, enabled = true) {
  const client = useQueryClient();
  const q = useQuery({ queryKey: notionKeys.view(repo), queryFn: () => call("notion.get", { repo }), enabled, refetchOnMount: "always", refetchInterval: (s) => (s.state.data?.syncing || s.state.data?.publishing ? 1_000 : false) });
  const busy = !!(q.data?.syncing || q.data?.publishing);
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !busy) {
      void client.invalidateQueries({ queryKey: keys.docs(repo) });
      void client.invalidateQueries({ queryKey: ["doc", repo] });
      void client.invalidateQueries({ queryKey: notionKeys.connection });
    }
    was.current = busy;
  }, [busy, client, repo]);
  return q;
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
    sync: useMutation({ mutationFn: () => call("notion.sync", { repo }), onSuccess: put }),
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
