import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type DecisionDraft, type DecisionStatus, type DecisionsView } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export { useDecisions } from "../../entities/decision";

export function useDecisionActions(repo: string) {
  const client = useQueryClient();
  const put = (v: DecisionsView) => {
    client.setQueryData(keys.decisions(repo), v);
    void client.invalidateQueries({ queryKey: keys.docs(repo) });
  };
  return {
    accept: useMutation({ mutationFn: (draft: DecisionDraft) => call("decisions.accept", { repo, draft }), onSuccess: put }),
    dismiss: useMutation({ mutationFn: (id: string) => call("decisions.dismiss", { repo, id }), onSuccess: put }),
    status: useMutation({ mutationFn: ({ path, status }: { path: string; status: DecisionStatus }) => call("decisions.status", { repo, path, status }), onSuccess: put }),
  };
}
