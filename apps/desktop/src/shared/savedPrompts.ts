import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type SavedPrompt } from "@threadline/api-client";
import { create } from "zustand";

export type { SavedPrompt };

const key = (repo: string) => ["prompts", repo] as const;
const none: SavedPrompt[] = [];

/** Prompts saved for a repository in the daemon's app data, shared by every window. */
export function useRepoPrompts(repo: string | undefined) {
  const client = useQueryClient();
  const query = useQuery({ queryKey: key(repo ?? ""), queryFn: () => call("prompts.list", { repo: repo ?? "" }), enabled: !!repo });
  const set = (list: SavedPrompt[]) => client.setQueryData(key(repo ?? ""), list);
  const save = useMutation({ mutationFn: (text: string) => call("prompts.save", { repo: repo ?? "", text }), onSuccess: set });
  const remove = useMutation({ mutationFn: (id: string) => call("prompts.remove", { repo: repo ?? "", id }), onSuccess: set });
  return { list: query.data ?? none, loading: query.isPending && !!repo, error: query.error ?? save.error ?? remove.error, save, remove };
}

type Pending = {
  /** A prompt picked outside the composer (⌘K), waiting for the chat of `feature` to take it. */
  pending: { feature: string; text: string; send?: boolean } | null;
  insert: (feature: string, text: string) => void;
  /** Sends `text` from the chat of `feature`, with the agent and model picked there. */
  send: (feature: string, text: string) => void;
  take: (feature: string) => { text: string; send?: boolean } | null;
};

export const usePromptInsert = create<Pending>()((set, get) => ({
  pending: null,
  insert: (feature, text) => set({ pending: { feature, text } }),
  send: (feature, text) => set({ pending: { feature, text, send: true } }),
  take: (feature) => {
    const pending = get().pending;
    if (!pending || pending.feature !== feature) return null;
    set({ pending: null });
    return pending;
  },
}));
