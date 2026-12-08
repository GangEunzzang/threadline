export const keys = {
  recent: ["recent"] as const,
  agents: ["agents"] as const,
  setup: (repo: string) => ["setup", repo] as const,
  features: (repo: string) => ["features", repo] as const,
  feature: (repo: string, id: string) => ["feature", repo, id] as const,
  thread: (repo: string, id: string) => ["thread", repo, id] as const,
  checks: (repo: string, id: string) => ["checks", repo, id] as const,
  shipOptions: (repo: string, id: string, version: number) => ["ship-options", repo, id, version] as const,
  designVariants: (repo: string, id: string, round: number) => ["design-variants", repo, id, round] as const,
  designFile: (repo: string, id: string, path: string, version: number) => ["design-file", repo, id, path, version] as const,
  diff: (repo: string, id: string, path: string, version: number) => ["diff", repo, id, path, version] as const,
};
