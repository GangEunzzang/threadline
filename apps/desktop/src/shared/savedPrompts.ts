import { create } from "zustand";
import { persist } from "zustand/middleware";

export type SavedPrompt = { id: string; name: string; text: string };

type State = {
  byRepo: Record<string, SavedPrompt[]>;
  /** A prompt picked outside the composer (⌘K), waiting for the chat of `feature` to take it. */
  pending: { feature: string; text: string } | null;
  save: (repo: string, text: string, name?: string) => SavedPrompt | null;
  remove: (repo: string, id: string) => void;
  insert: (feature: string, text: string) => void;
  take: (feature: string) => string | null;
};

/** A short name from the prompt's first line, for lists and ⌘K. */
export function promptName(text: string): string {
  const first = text.trim().split("\n")[0]?.trim() ?? "";
  return first.length > 48 ? `${first.slice(0, 48).trimEnd()}…` : first;
}

/** Prompts saved per repository on this Mac, to insert into any chat in it. */
export const useSavedPrompts = create<State>()(
  persist(
    (set, get) => ({
      byRepo: {},
      pending: null,
      save: (repo, text, name) => {
        const body = text.trim();
        if (!body) return null;
        const list = get().byRepo[repo] ?? [];
        const same = list.find((p) => p.text === body);
        if (same) return same;
        const prompt = { id: `p${Date.now().toString(36)}${list.length}`, name: name?.trim() || promptName(body), text: body };
        set((s) => ({ byRepo: { ...s.byRepo, [repo]: [...list, prompt] } }));
        return prompt;
      },
      remove: (repo, id) => set((s) => ({ byRepo: { ...s.byRepo, [repo]: (s.byRepo[repo] ?? []).filter((p) => p.id !== id) } })),
      insert: (feature, text) => set({ pending: { feature, text } }),
      take: (feature) => {
        const pending = get().pending;
        if (!pending || pending.feature !== feature) return null;
        set({ pending: null });
        return pending.text;
      },
    }),
    { name: "threadline.savedPrompts", partialize: (s) => ({ byRepo: s.byRepo }) },
  ),
);

const none: SavedPrompt[] = [];

export function useRepoPrompts(repo: string | undefined): SavedPrompt[] {
  return useSavedPrompts((s) => (repo ? s.byRepo[repo] : undefined) ?? none);
}
