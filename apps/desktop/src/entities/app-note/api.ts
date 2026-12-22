import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AppNotesView, type FeatureId, type AppNoteDraft } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useAppNotes(repo: string, id: FeatureId) {
  return useQuery({ queryKey: keys.appNotes(repo, id), queryFn: () => call("app_notes.get", { repo, id }) });
}

export type NoteAction =
  | { do: "add"; note: AppNoteDraft }
  | { do: "resolve"; note: number; resolved: boolean }
  | { do: "remove"; note: number }
  | { do: "send"; notes?: number[] };

function run(repo: string, id: FeatureId, a: NoteAction): Promise<AppNotesView> {
  switch (a.do) {
    case "add":
      return call("app_notes.add", { repo, id, note: a.note });
    case "resolve":
      return call("app_notes.resolve", { repo, id, note: a.note, resolved: a.resolved });
    case "remove":
      return call("app_notes.remove", { repo, id, note: a.note });
    case "send":
      return call("app_notes.send", a.notes ? { repo, id, notes: a.notes } : { repo, id });
  }
}

export function useNoteAction(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: NoteAction) => run(repo, id, a),
    onSuccess: (view, a) => {
      client.setQueryData(keys.appNotes(repo, id), view);
      if (a.do === "send") void client.invalidateQueries({ queryKey: keys.feature(repo, id) });
    },
  });
}

export function useNoteShot(repo: string, id: FeatureId, note: number, has: boolean) {
  return useQuery({ queryKey: [...keys.appNotes(repo, id), "shot", note], queryFn: () => call("app_notes.shot", { repo, id, note }), enabled: has, staleTime: Infinity });
}
