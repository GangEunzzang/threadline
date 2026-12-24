import type { Project, RepoInfo } from "@threadline/api-client";
import { projectOf, repoLabel, sameMachine } from "../../shared/projects";

export type Candidate = RepoInfo & { opened: boolean; /** Another project it would move out of. */ elsewhere: string | null };

/** What can be grouped with `from`: the project's own, the sidebar's, then the ones found on disk, each once. */
export function candidates({ from, project, projects, opened, found, gone }: { from: string; project: Project | null; projects: Project[]; opened: RepoInfo[]; found: RepoInfo[]; gone: Set<string> }): Candidate[] {
  const members = (project?.repos ?? []).map((path) => [...opened, ...found].find((r) => r.path === path) ?? { path, name: repoLabel(path), branch: "" });
  const seen = new Set<string>();
  const list = [...members, ...[...opened].sort((a, b) => Number(b.path === from) - Number(a.path === from)), ...found].filter((r) => {
    if (seen.has(r.path)) return false;
    seen.add(r.path);
    return project?.repos.includes(r.path) || r.path === from || (!gone.has(r.path) && sameMachine(from, [r.path]).length > 0);
  });
  return list.map((r) => {
    const other = projectOf(projects, r.path);
    return { ...r, opened: opened.some((o) => o.path === r.path), elsewhere: other && other.id !== project?.id ? other.name : null };
  });
}

/** Matches a name or folder; what is already picked stays in sight. */
export function narrow<T extends { name: string; path: string }>(list: T[], query: string, picked: string[]): T[] {
  const q = query.trim().toLowerCase();
  return q ? list.filter((r) => picked.includes(r.path) || r.name.toLowerCase().includes(q) || r.path.toLowerCase().includes(q)) : list;
}
