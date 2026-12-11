import type { AgentLink } from "@threadline/api-client";

export type LinkState = "absent" | "ready" | "connected" | "outdated";

/** What a row offers: Connect, Update and Disconnect, or nothing when the agent isn't installed. */
export function linkState(link: AgentLink): LinkState {
  if (link.connected) return link.current ? "connected" : "outdated";
  return link.found ? "ready" : "absent";
}
