import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
import { keys } from "../../../shared/queryKeys";
import type { DesignToken, TokenKind } from "./model/tokens";

/** The repository's design tokens, as the editor's pickers use them. */
export function useSystemTokens(repo: string) {
  return useQuery({
    queryKey: keys.system(repo),
    queryFn: () => call("ds.get", { repo }),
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
