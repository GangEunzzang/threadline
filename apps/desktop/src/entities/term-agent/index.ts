import { useMutation, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { call, type TermAgentStatus } from "@threadline/api-client";
import { keys } from "../../shared/queryKeys";
import { callsYou, replace } from "./model";

export { callsYou, missingHooks, untrustedHooks, mostUrgent, ofFeature, rollUp, type RollUp } from "./model";
export { TermAgentDot, termAgentText, useTermAgentText } from "./TermAgentDot";
export { HookConsentDialog, useHookConsent } from "./HookConsent";
export { useHookTrust } from "./HookTrust";

export function useTermAgents(enabled = true) {
  return useQuery({ queryKey: keys.termAgents, queryFn: () => call("term_agents.list"), enabled, staleTime: Infinity });
}

/** Puts a live change into the list; true when it's worth telling the person. */
export function applyTermAgent(client: QueryClient, pane: string, status: TermAgentStatus | null): boolean {
  const before = client.getQueryData<TermAgentStatus[]>(keys.termAgents)?.find((s) => s.pane === pane);
  client.setQueryData<TermAgentStatus[]>(keys.termAgents, (list) => replace(list, pane, status));
  return callsYou(before, status);
}

export function useAgentHooks(enabled = true) {
  return useQuery({ queryKey: keys.agentHooks, queryFn: () => call("agent_hooks.status"), enabled, staleTime: 60_000 });
}

/** What installing the hooks would write, for the consent dialog. */
export const planAgentHooks = (agents?: string[]) => call("agent_hooks.plan", agents ? { agents } : {});

export function useSetAgentHooks() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ on, agents, consent }: { on: boolean; agents?: string[]; consent?: string }) =>
      on ? call("agent_hooks.install", { ...(agents ? { agents } : {}), ...(consent ? { consent } : {}) }) : call("agent_hooks.uninstall", agents ? { agents } : {}),
    onSuccess: (v) => client.setQueryData(keys.agentHooks, v),
  });
}
