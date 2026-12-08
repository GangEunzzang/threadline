export const keys = {
  recent: ["recent"] as const,
  agents: ["agents"] as const,
  features: (repo: string) => ["features", repo] as const,
  feature: (repo: string, id: string) => ["feature", repo, id] as const,
  thread: (repo: string, id: string) => ["thread", repo, id] as const,
  diff: (repo: string, id: string, path: string, version: number) => ["diff", repo, id, path, version] as const,
};
