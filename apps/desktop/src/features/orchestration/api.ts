import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";

export function useWorkers(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: keys.workers(repo, id),
    queryFn: () => call("workers.get", { repo, id }),
    refetchInterval: (query) => {
      const view = query.state.data;
      return view && [view.lead, ...view.workers].some((w) => w.state === "working" || w.check_running || w.screen_running) ? 2_000 : false;
    },
  });
}

export function useReply(repo: string, lead: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, answer }: { id: FeatureId; answer: string }) => call("worker.reply", { repo, id, answer }),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.workers(repo, lead) }),
  });
}

export function useStopAll(repo: string, id: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call("workers.stop", { repo, id }),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.workers(repo, id) }),
  });
}

export function useSendMail(repo: string, lead: FeatureId) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ to, text }: { to: FeatureId; text: string }) => call("mail.send", { repo, to, kind: "send", text }),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.workers(repo, lead) }),
  });
}
