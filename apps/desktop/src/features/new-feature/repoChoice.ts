import type { RepoPick } from "@threadline/api-client";
import { useState } from "react";
import { projectOf, sameMachine, useProjects } from "../../shared/projects";

/** What the create call takes for the repositories left on, each with the branch it starts from. */
export function repoPicks(members: string[], off: string[], from: Record<string, string>): RepoPick[] {
  return members.filter((m) => !off.includes(m)).map((repo) => (from[repo] ? { repo, from: from[repo] } : { repo }));
}

/** The other repositories of the project, all on until one is turned off. */
export function useRepoChoice(repo: string) {
  const projects = useProjects();
  const project = projectOf(projects.data, repo);
  const members = sameMachine(repo, project?.repos ?? []);
  const [off, setOff] = useState<string[]>([]);
  const [from, setFrom] = useState<Record<string, string>>({});
  return {
    project,
    projects: projects.data,
    members,
    off,
    from,
    toggle: (path: string) => setOff((o) => (o.includes(path) ? o.filter((p) => p !== path) : [...o, path])),
    start: (path: string, branch: string) => setFrom((f) => ({ ...f, [path]: branch })),
    picks: repoPicks(members, off, from),
  };
}

export type RepoChoice = ReturnType<typeof useRepoChoice>;
