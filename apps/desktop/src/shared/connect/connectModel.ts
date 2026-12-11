import type { Connection, Service } from "@threadline/api-client";

export const SERVICE_LABEL: Record<Service, string> = {
  github: "GitHub",
  gitlab: "GitLab",
  bitbucket: "Bitbucket",
  azure: "Azure DevOps",
  gitea: "Gitea",
  linear: "Linear",
  jira: "Jira",
};

/** What the row offers first when the account isn't connected. */
export type Primary = { kind: "use"; id: string; source: string } | { kind: "sign_in" } | { kind: "code" } | { kind: "register" };

export function primaryAction(c: Connection): Primary | null {
  if (c.state === "connected") return null;
  const found = c.state === "off" ? c.found[0] : undefined;
  if (found) return { kind: "use", id: found.id, source: found.source };
  if (c.way === "code") return { kind: "code" };
  if (c.way === "register") return { kind: "register" };
  return { kind: "sign_in" };
}

/** Parts of the line under the name: who, how, and where. */
export function accountLine(c: Connection, via: (c: Connection) => string): string[] {
  const parts: string[] = [];
  if (c.account) parts.push(c.account.name === c.account.login ? c.account.name : `${c.account.name} (${c.account.login})`);
  parts.push(via(c));
  if (c.place && !c.place.includes("gitlab.com")) parts.push(c.place.replace(/^https?:\/\//, ""));
  return parts.filter(Boolean);
}

export function initials(name: string): string {
  const words = name.trim().split(/[\s._@-]+/).filter(Boolean);
  return ((words[0]?.[0] ?? "") + (words[1]?.[0] ?? "")).toUpperCase() || "?";
}
