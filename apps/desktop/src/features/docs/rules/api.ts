import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type ContextHook, type EnforceView, type RuleCheck, type RuleLayer, type RulesView } from "@threadline/api-client";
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

/** What turning the session-start pointer on would write into the agents' settings. */
export const planContextHook = (repo: string) => call("context.hook_plan", { repo });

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
    consentAll: useMutation({ mutationFn: ({ folders, allow }: { folders: string[]; allow: boolean }) => call("rules.consent_all", { repo, folders, allow }), onSuccess: put }),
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
    onStart: useMutation({ mutationFn: ({ on, consent }: { on: boolean; consent?: string }) => call("context.on_start", { repo, on, ...(consent ? { consent } : {}) }), onSuccess: putHook }),
  };
}

export function useEnforce(repo: string) {
  return useQuery({
    queryKey: keys.enforce(repo),
    queryFn: () => call("rules.enforce", { repo }),
    refetchOnWindowFocus: true,
    refetchInterval: (q) => ((q.state.data?.naming.length ?? 0) > 0 ? 2_000 : false),
  });
}

export function useEnforceActions(repo: string) {
  const client = useQueryClient();
  const put = (v: EnforceView) => client.setQueryData(keys.enforce(repo), v);
  const putAndRules = (v: EnforceView) => {
    put(v);
    void client.invalidateQueries({ queryKey: keys.rules(repo) });
    void client.invalidateQueries({ queryKey: ["rule-text", repo] });
  };
  return {
    save: useMutation({ mutationFn: (check: RuleCheck) => call("rules.check.save", { repo, check }), onSuccess: put }),
    remove: useMutation({ mutationFn: (id: string) => call("rules.check.remove", { repo, id }), onSuccess: put }),
    hooks: useMutation({ mutationFn: (on: boolean) => call("rules.hooks", { repo, on }), onSuccess: put }),
    accept: useMutation({ mutationFn: ({ id, layer }: { id: string; layer: RuleLayer }) => call("rules.correction.accept", { repo, id, layer }), onSuccess: putAndRules }),
    dismiss: useMutation({ mutationFn: (id: string) => call("rules.correction.dismiss", { repo, id }), onSuccess: put }),
    name: useMutation({ mutationFn: (id: string) => call("rules.correction.name", { repo, id }), onSuccess: put }),
  };
}

/** The id a new check for `rule` would get; the editor shows it for the person to keep or change. */
export function useCheckId(repo: string, rule: string, enabled: boolean) {
  return useQuery({ queryKey: ["rule-check-id", repo, rule], queryFn: () => call("rules.check.id", { repo, rule }), enabled, staleTime: 0, gcTime: 0 });
}

export function suggestCheck(repo: string, rule: string) {
  return call("rules.check.suggest", { repo, rule });
}
