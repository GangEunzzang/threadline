import type { FeatureId, ResourceItem, ResourcesView, ResourceState } from "@threadline/api-client";

export function bytes(n: number): string {
  if (n >= 1024 ** 3) return `${(n / 1024 ** 3).toFixed(1)} GB`;
  if (n >= 1024 ** 2) return `${Math.round(n / 1024 ** 2)} MB`;
  if (n >= 1024) return `${Math.round(n / 1024)} KB`;
  return `${n} B`;
}

/** `ps` reports percent of one core; above 100 means more than one core. */
export function cpu(n: number): string {
  return n >= 10 ? `${Math.round(n)}%` : `${n.toFixed(1)}%`;
}

/** Items of one feature (or of the background service) shown together, busiest first. */
export type Group = {
  key: string;
  repo: string;
  repoName: string;
  feature: FeatureId | null;
  title: string | null;
  items: ResourceItem[];
  cpu: number;
  memory: number;
  state: ResourceState;
};

const ORDER: Record<ResourceState, number> = { working: 0, idle: 1, asleep: 2 };

export function groups(items: ResourceItem[]): Group[] {
  const map = new Map<string, Group>();
  for (const item of items) {
    const key = item.feature ? `${item.repo}#${item.feature}` : item.kind === "daemon" ? "daemon" : `${item.repo}#${item.id}`;
    const g = map.get(key) ?? { key, repo: item.repo, repoName: item.repo_name, feature: item.feature, title: item.title, items: [], cpu: 0, memory: 0, state: "asleep" as ResourceState };
    g.items.push(item);
    g.cpu += item.cpu;
    g.memory += item.memory;
    if (ORDER[item.state] < ORDER[g.state]) g.state = item.state;
    map.set(key, g);
  }
  const list = [...map.values()];
  list.forEach((g) => g.items.sort((a, b) => ORDER[a.state] - ORDER[b.state] || b.memory - a.memory));
  return list.sort((a, b) => Number(a.key === "daemon") - Number(b.key === "daemon") || ORDER[a.state] - ORDER[b.state] || b.memory - a.memory);
}

/** Minutes until idle parts sleep; 0 is never. */
export const SLEEP_CHOICES = [15, 30, 60, 0] as const;

export function memoryShare(used: number, total: number): number {
  return total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
}

/** The Mac's memory is short and Threadline holds something it could stop or put to sleep; otherwise the warning would only alarm. */
export function memoryAlert(v: ResourcesView): "warn" | "critical" | null {
  const level = v.machine?.pressure ?? "normal";
  if (level === "normal") return null;
  return v.idle_memory > 0 || v.items.some((i) => i.kind !== "daemon" && i.state !== "asleep") ? level : null;
}
