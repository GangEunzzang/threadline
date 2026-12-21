import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ContextHook, type RulesView } from "@threadline/api-client";
import { keys } from "../../../shared/queryKeys";

export function useRules(repo: string) {
  return useQuery({
    queryKey: keys.rules(repo),
    queryFn: () => call("rules.get", { repo }),
    refetchOnWindowFocus: true,
    refetchOnMount: "always",
    refetchInterval: (q) => (q.state.data?.drafting || (q.state.data?.summarising.length ?? 0) > 0 ? 2_000 : false),
  });
}

export function useRuleText(repo: string, path: string | null) {
  return useQuery({ queryKey: keys.ruleText(repo, path ?? ""), queryFn: () => call("rules.read", { repo, path: path ?? "" }), enabled: !!path, retry: false });
}

export function useContextHook(repo: string) {
  return useQuery({ queryKey: keys.contextHook(repo), queryFn: () => call("context.hook", { repo }) });
}

export function useRuleActions(repo: string) {
  const client = useQueryClient();
  const put = (v: RulesView) => {
    client.setQueryData(keys.rules(repo), v);
    void client.invalidateQueries({ queryKey: ["rules-here", repo] });
  };
  const putHook = (v: ContextHook) => {
    client.setQueryData(keys.contextHook(repo), v);
    void client.invalidateQueries({ queryKey: keys.rules(repo) });
  };
  return {
    consent: useMutation({ mutationFn: ({ folder, allow }: { folder: string; allow: boolean | null }) => call("rules.consent", { repo, folder, allow }), onSuccess: put }),
    dismiss: useMutation({ mutationFn: (id: string) => call("rules.dismiss", { repo, id }), onSuccess: put }),
    repoint: useMutation({ mutationFn: (id: string) => call("rules.repoint", { repo, id }), onSuccess: put }),
    settle: useMutation({ mutationFn: (id: string) => call("rules.settle", { repo, id }), onSuccess: () => void client.invalidateQueries({ queryKey: keys.features(repo) }) }),
    summarise: useMutation({ mutationFn: (path: string) => call("rules.summarise", { repo, path }), onSuccess: put }),
    draft: useMutation({
      mutationFn: () => call("rules.draft", { repo }),
      onSuccess: (v) => {
        put(v);
        void client.invalidateQueries({ queryKey: keys.features(repo) });
      },
    }),
    onStart: useMutation({ mutationFn: (on: boolean) => call("context.on_start", { repo, on }), onSuccess: putHook }),
  };
}
