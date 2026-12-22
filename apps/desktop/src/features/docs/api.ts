import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type DocKind, type DocPinOp, type DocsView, type FeatureId, type GapKind, type Purpose } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useDocs(repo: string) {
  return useQuery({ queryKey: keys.docs(repo), queryFn: () => call("docs.get", { repo }), refetchOnWindowFocus: true, refetchOnMount: "always", refetchInterval: (q) => (q.state.data?.sorting || q.state.data?.reading_code || q.state.data?.drafts.some((d) => d.state === "drafting") ? 2_000 : false) });
}

/** `version` (when the doc last changed) rereads the text when the docs list says it changed. */
export function useDoc(repo: string, path: string | null, version?: number | null) {
  return useQuery({ queryKey: [...keys.doc(repo, path ?? ""), version ?? null], queryFn: () => call("docs.read", { repo, path: path ?? "" }), enabled: !!path, retry: false, refetchOnWindowFocus: true });
}

export function useDocImage(repo: string, path: string | null, load?: (path: string) => Promise<string>) {
  return useQuery({
    queryKey: [...keys.docImage(repo, path ?? ""), load ? "files" : "docs"],
    queryFn: () => (load ? load(path ?? "") : call("docs.image", { repo, path: path ?? "" })),
    enabled: !!path,
    retry: false,
    staleTime: 300_000,
  });
}

export function useDocSearch(repo: string, query: string) {
  return useQuery({ queryKey: keys.docSearch(repo, query), queryFn: () => call("docs.search", { repo, query }), enabled: query.trim().length > 0, placeholderData: (prev) => prev });
}

type Target = { id: FeatureId; path: string };

export function useDocActions(repo: string) {
  const client = useQueryClient();
  const put = (v: DocsView) => client.setQueryData(keys.docs(repo), v);
  const refresh = () => void client.invalidateQueries({ queryKey: keys.docs(repo) });
  return {
    accept: useMutation({ mutationFn: ({ id, path, text }: Target & { text?: string }) => call("docs.accept", { repo, id, path, text: text ?? null }), onSuccess: refresh }),
    dismiss: useMutation({ mutationFn: ({ id, path }: Target) => call("docs.dismiss", { repo, id, path }), onSuccess: put }),
    restore: useMutation({ mutationFn: ({ id, path }: Target) => call("docs.restore", { repo, id, path }), onSuccess: put }),
    draft: useMutation({ mutationFn: (id: FeatureId) => call("docs.draft", { repo, id }), onSuccess: put }),
    stop: useMutation({ mutationFn: (id: FeatureId) => call("docs.stop", { repo, id }), onSuccess: put }),
    file: useMutation({ mutationFn: ({ path, kind, screen, purpose }: { path: string; kind?: DocKind; screen?: string; purpose?: Purpose }) => call("docs.file", { repo, path, kind: kind ?? null, screen: screen ?? null, purpose: purpose ?? null }), onSuccess: put }),
    pin: useMutation({ mutationFn: ({ path, op }: { path: string; op: DocPinOp }) => call("docs.pin", { repo, path, op }), onSuccess: (v, { op }) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.docCheck(repo) });
        if (op.op === "rewrite") void client.invalidateQueries({ queryKey: keys.features(repo) });
      } }),
    regenerate: useMutation({ mutationFn: () => call("docs.regenerate", { repo }), onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: ["doc", repo] });
      } }),
    wikiDraft: useMutation({ mutationFn: (path: string) => call("docs.wiki_draft", { repo, path }), onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.features(repo) });
      } }),
    gap: useMutation({ mutationFn: ({ area, need }: { area: string; need: GapKind }) => call("docs.gap", { repo, area, need }), onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.features(repo) });
      } }),
    reviewed: useMutation({ mutationFn: (path: string) => call("docs.reviewed", { repo, path }), onSuccess: put }),
    update: useMutation({ mutationFn: (path: string) => call("docs.update", { repo, path }), onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.features(repo) });
      } }),
    sort: useMutation({ mutationFn: () => call("docs.sort", { repo }), onSuccess: put }),
    start: useMutation({ mutationFn: () => call("docs.start", { repo }), onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.features(repo) });
      } }),
  };
}

/** Asks a question of the docs and code; `ask` holds the question as it stands, asked again every second while the agent answers. */
export function useAsk(repo: string) {
  const client = useQueryClient();
  const start = useMutation({ mutationFn: (question: string) => call("docs.ask", { repo, question }) });
  const id = start.data?.id ?? null;
  const asked = useQuery({ queryKey: ["doc-ask", repo, id], queryFn: () => call("docs.asked", { repo, id: id ?? "" }), enabled: !!id, initialData: start.data, refetchInterval: (q) => (q.state.data?.state === "answering" ? 1_000 : false) });
  const stop = useMutation({ mutationFn: () => call("docs.ask_stop", { repo, id: id ?? "" }), onSuccess: (v) => client.setQueryData(["doc-ask", repo, id], v) });
  const save = useMutation({ mutationFn: () => call("docs.ask_save", { repo, id: id ?? "" }), onSuccess: (v) => {
      client.setQueryData(keys.docs(repo), v);
      void client.invalidateQueries({ queryKey: ["doc-ask", repo, id] });
      void client.invalidateQueries({ queryKey: keys.features(repo) });
    } });
  return { start, ask: start.isPending ? null : (asked.data ?? null), stop, save };
}

export function useDocCheck(repo: string, enabled: boolean) {
  return useQuery({ queryKey: keys.docCheck(repo), queryFn: () => call("docs.check", { repo }), enabled, staleTime: 10_000 });
}
