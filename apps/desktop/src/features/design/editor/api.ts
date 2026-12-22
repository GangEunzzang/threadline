import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../../shared/queryKeys";
import type { DesignToken, TokenKind } from "./model/tokens";

/** The tokens of the design set a design is drawn with, as the editor's pickers use them. */
export function useSystemTokens(repo: string, set?: string | null) {
  return useQuery({
    queryKey: keys.system(repo, set),
    queryFn: () => call("ds.get", set ? { repo, set } : { repo }),
    staleTime: 60_000,
    select: (view): DesignToken[] => view.tokens.map((t) => ({ name: t.name, value: t.value, kind: t.kind as TokenKind, source: "system" as const })),
  });
}

export function useSendEdits(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ round, key, allowCommands }: { round: number; key: string; allowCommands: boolean }) => call("design.edits_send", { repo, id, round, key, allow_commands: allowCommands }),
    onSuccess: (view: FeatureView) => {
      client.setQueryData(keys.feature(repo, id), view);
      void client.invalidateQueries({ queryKey: keys.thread(repo, id) });
    },
  });
}
