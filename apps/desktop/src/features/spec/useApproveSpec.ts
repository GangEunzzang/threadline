import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { useGuide } from "../../shared/guide";
import { keys } from "../../shared/queryKeys";

export function useApproveSpec(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("spec.approve", { repo, id }),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, id), view);
      useGuide.getState().show("design");
    },
  });
}
