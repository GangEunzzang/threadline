import type { CiState, CiView, FeatureView, PrWatch, WorkThread } from "@threadline/api-client";

/** The number at the end of a pull request's address. */
export function prNumber(url: string | null | undefined): number | null {
  const m = url?.match(/\/pulls?\/(\d+)/);
  return m ? Number(m[1]) : null;
}

const RANK: Record<CiState, number> = { failed: 0, running: 1, ready: 2, passed: 3, none: 4 };

/** Of several watched pull requests, the one whose checks most need a look. */
export function mostPressing(prs: PrWatch[]): PrWatch | null {
  return [...prs].sort((a, b) => RANK[a.state] - RANK[b.state] || b.number - a.number)[0] ?? null;
}

/** The watched pull requests a collected thread holds. */
export function watchedOf(view: CiView | undefined, thread: Pick<WorkThread, "prs">): PrWatch[] {
  const numbers = new Set(thread.prs.map((p) => p.number));
  return (view?.prs ?? []).filter((p) => numbers.has(p.number));
}

/** The watched pull request of a feature: the one it shipped, else one on its branch. */
export function watchedFor(view: CiView | undefined, f: Pick<FeatureView, "id" | "shipped" | "last_run">): PrWatch | null {
  const prs = view?.prs ?? [];
  const shipped = prNumber(f.shipped?.url);
  return prs.find((p) => p.feature === f.id || p.number === shipped) ?? (f.shipped ? null : (prs.find((p) => p.branch === f.last_run?.branch) ?? null));
}

/** What holds a pull request whose checks passed, for the words after "Checks passed". */
export type Hold = "changes" | "review" | "conflicts" | "behind" | "draft" | null;

export function holdOf(pr: PrWatch): Hold {
  if (pr.state !== "passed") return null;
  if (pr.review === "changes_requested") return "changes";
  if (pr.draft) return "draft";
  if (pr.merge_state === "dirty") return "conflicts";
  if (pr.merge_state === "behind") return "behind";
  if (pr.review === "required" || pr.merge_state === "blocked") return "review";
  return null;
}

/** Checks that finished and how many count, skipped ones left out. */
export function progress(pr: PrWatch): { done: number; all: number } {
  const counted = pr.checks.filter((c) => c.state !== "skipped");
  return { done: counted.filter((c) => c.state !== "pending").length, all: counted.length };
}

export function failingNames(pr: PrWatch): string[] {
  return pr.checks.filter((c) => c.state === "fail").map((c) => c.name);
}

/** Whether to ask about merging automatically: asked once per repository, the first time one of your pull requests is ready. */
export function asksAutoMerge(view: CiView | undefined): boolean {
  return !!view && view.settings.watch && !view.settings.auto_merge && !view.settings.auto_merge_asked && view.prs.some((p) => p.state === "ready");
}
