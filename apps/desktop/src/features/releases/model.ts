import type { Release, ReleasesView, ReleaseStep } from "@threadline/api-client";

export function activeRelease(view: ReleasesView): Release | undefined {
  return view.releases.find((r) => r.state === "running" || r.state === "waiting_for_user");
}

export function production(view: ReleasesView) {
  return view.environments.find((e) => e.environment.kind === "production");
}

/** A release can be rolled back to when its code reached production and isn't what's live there now. */
export function canRollBack(release: Release, view: ReleasesView): boolean {
  const prod = production(view);
  if (!prod || release.kind === "preview" || activeRelease(view)) return false;
  const reached = release.steps.some((s) => s.kind === "deploy" && s.state === "passed" && s.environment === prod.environment.name);
  return reached && !!release.commit && prod.live_commit !== release.commit;
}

export function stepMs(step: ReleaseStep, now = Date.now()): number | null {
  if (step.started_ms == null) return null;
  return (step.finished_ms ?? now) - step.started_ms;
}

/** Where the release got to, for its history row: the environments its deploys reached. */
export function reached(release: Release): string[] {
  return release.steps.filter((s) => s.kind === "deploy" && s.state === "passed" && s.environment).map((s) => s.environment as string);
}

