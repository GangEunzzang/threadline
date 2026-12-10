import type { GitHost } from "@threadline/api-client";

export const HOST_LABEL: Record<GitHost, string> = {
  github: "GitHub",
  gitlab: "GitLab",
  bitbucket: "Bitbucket",
  azure: "Azure DevOps",
  gitea: "Gitea",
};

/** `#7` for a pull request link, `!7` for a GitLab merge request. */
export function prNumber(url: string | null | undefined): string | null {
  if (!url) return null;
  const m = url.match(/\/(?:pull|pulls|pull-requests|pullrequest|merge_requests)\/(\d+)/);
  if (!m) return null;
  return `${url.includes("/merge_requests/") ? "!" : "#"}${m[1]}`;
}
