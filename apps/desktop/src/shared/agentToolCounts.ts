import { useQuery } from "@tanstack/react-query";
import { call, type ToolsHub } from "@threadline/api-client";

export const hubKey = (repo: string) => ["tools-hub", repo];

/** Every agent's MCP servers and skills on this Mac, as the Tools for agents screen lists them. */
export function useToolsHub(repo: string) {
  return useQuery({ queryKey: hubKey(repo), queryFn: () => call("tools_hub.get", { repo }) });
}

export type AgentToolCounts = { servers: number; skills: number };

/** How many MCP servers and skills there are across all agents: the one number every screen shows. */
export function agentToolCounts(hub: ToolsHub): AgentToolCounts {
  return { servers: hub.servers.length, skills: hub.skills.length };
}

export function useAgentToolCounts(repo: string): AgentToolCounts | null {
  const hub = useToolsHub(repo);
  return hub.data ? agentToolCounts(hub.data) : null;
}
