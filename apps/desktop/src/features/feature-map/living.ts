import type { ChangeCause, JourneyRepair, MapChange, MapScreenView } from "@threadline/api-client";

/** `a1b2c3d Rename the tab`, or `FEAT-3 Coupons` when a feature shipped it. */
export function causeLabel(c: ChangeCause): string {
  if (c.commit) return `${c.commit} ${c.title}`;
  if (c.feature && !c.title.includes(c.feature)) return `${c.feature} ${c.title}`;
  return c.title;
}

export function changeCounts(changes: MapChange[]): { added: number; removed: number; stale: number } {
  return {
    added: changes.filter((c) => c.kind === "added").length,
    removed: changes.filter((c) => c.kind === "removed").length,
    stale: changes.filter((c) => c.kind === "out_of_date").length,
  };
}

/** The repair to show on a screen: one in progress, or the last one's result while the screen is still out of date. */
export function shownRepair(view: MapScreenView | undefined): JourneyRepair | null {
  const r = view?.repair;
  if (!r) return null;
  if (r.state === "building" || r.state === "checking") return r;
  return (view?.out_of_date.length ?? 0) > 0 ? r : null;
}

/** "Update journey" is offered when a change broke the screen's journey and no agent is on it. */
export function canUpdateJourney(view: MapScreenView | undefined): boolean {
  if (!view || view.out_of_date.length === 0 || view.health !== "failing") return false;
  const r = view.repair;
  return !r || r.state === "failed";
}
