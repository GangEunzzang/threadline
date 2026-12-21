import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type QuickItem, type QuickView } from "@threadline/api-client";
import { create } from "zustand";

export type { QuickItem };

const key = (repo: string, id: FeatureId | null) => ["quick", repo, id ?? ""] as const;
const none: QuickView = { items: [], vars: { branch: "", worktree: "", feature: "", repo: "", base: "" } };

/** Terminal commands saved for a repository plus the scripts its folder declares, filled in for one feature. */
export function useQuickCommands(repo: string | undefined, id: FeatureId | null, enabled = true) {
  const client = useQueryClient();
  const query = useQuery({ queryKey: key(repo ?? "", id), queryFn: () => call("quick.list", { repo: repo ?? "", id: id ?? undefined }), enabled: !!repo && enabled, staleTime: 15_000 });
  const again = () => void client.invalidateQueries({ queryKey: ["quick", repo ?? ""] });
  const save = useMutation({ mutationFn: (c: { name: string; command: string }) => call("quick.save", { repo: repo ?? "", command: c.command, name: c.name || undefined }), onSuccess: again });
  const remove = useMutation({ mutationFn: (commandId: string) => call("quick.remove", { repo: repo ?? "", id: commandId }), onSuccess: again });
  return { view: query.data ?? none, loading: query.isPending && !!repo && enabled, error: query.error ?? save.error ?? remove.error, save, remove };
}

export type QuickWhere = "focused" | "split";

type Pending = {
  /** A command picked outside the terminal (⌘K), waiting for the terminal of `feature` to run it. */
  pending: { feature: string; run: string; where: QuickWhere } | null;
  run: (feature: string, run: string, where?: QuickWhere) => void;
  take: (feature: string) => { run: string; where: QuickWhere } | null;
};

export const useQuickRun = create<Pending>()((set, get) => ({
  pending: null,
  run: (feature, run, where = "focused") => set({ pending: { feature, run, where } }),
  take: (feature) => {
    const pending = get().pending;
    if (!pending || pending.feature !== feature) return null;
    set({ pending: null });
    return pending;
  },
}));
