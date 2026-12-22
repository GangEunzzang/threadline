import type { FeatureId, PortConflict, PortItem, PortParty } from "@threadline/api-client";

/** One feature's ports in the list of every repository. */
export type PortGroup = { key: string; repo: string; repoName: string; feature: FeatureId | null; title: string | null; items: PortItem[] };

export function groupPorts(items: PortItem[]): PortGroup[] {
  const map = new Map<string, PortGroup>();
  for (const item of items) {
    const key = `${item.repo}#${item.feature ?? ""}`;
    const g = map.get(key) ?? { key, repo: item.repo, repoName: item.repo_name, feature: item.feature, title: item.title, items: [] };
    g.items.push(item);
    map.set(key, g);
  }
  return [...map.values()];
}

export const rowKey = (i: PortItem) => `${i.repo}#${i.feature ?? ""}#${i.pid}#${i.port}`;

/** `*:4173`, `127.0.0.1:8000`, `[::1]:3000`. */
export function address(i: Pick<PortItem, "host" | "port">): string {
  return `${i.host.includes(":") ? `[${i.host}]` : i.host}:${i.port}`;
}

export function uptime(seconds: number | null): string {
  if (seconds == null) return "–";
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m`;
  if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h`;
  return `${Math.floor(seconds / 86_400)}d`;
}

export const partyName = (p: PortParty, withRepo: boolean) => (p.feature ? (withRepo ? `${p.repo_name} ${p.feature}` : p.feature) : p.repo_name);

/** Which sentence a conflict needs: who holds the port, and what the first other feature wanted from it. */
export function conflictShape(c: PortConflict): { holder: PortParty; other: PortParty; kind: "both" | "refused" | "preview"; more: number } | null {
  const [holder, other] = c.parties;
  if (!holder || !other || holder.claim !== "listening") return null;
  const kind = other.claim === "listening" ? "both" : other.claim === "refused" ? "refused" : "preview";
  return { holder, other, kind, more: c.parties.length - 2 };
}

/** Repository names are only worth showing when the parties are in different ones. */
export const spansRepos = (c: PortConflict) => new Set(c.parties.map((p) => p.repo)).size > 1;
