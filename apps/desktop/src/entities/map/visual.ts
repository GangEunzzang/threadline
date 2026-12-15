import type { FeatureScreen, ScreenChange, VisualBadge } from "@threadline/api-client";

/** More than this share of a screenshot's pixels must change for it to count, as on the daemon. */
export const CHANGED_SHARE = 0.01;

export const isChanged = (share: number) => share > CHANGED_SHARE;

export function changedPercent(share: number): number {
  if (share >= 1) return 100;
  return Math.max(1, Math.min(99, Math.round(share * 100)));
}

export type ScreenGroups = { changed: FeatureScreen[]; added: FeatureScreen[]; same: FeatureScreen[]; pending: FeatureScreen[] };

/** A feature's screens by what it did to them: changed, new, the same, or not captured in the feature yet. Most changed first. */
export function groupScreens(screens: FeatureScreen[]): ScreenGroups {
  const g: ScreenGroups = { changed: [], added: [], same: [], pending: [] };
  for (const s of screens) {
    const kind = s.visual?.kind;
    if (kind === "changed") g.changed.push(s);
    else if (kind === "new" || (s.added && kind)) g.added.push(s);
    else if (kind === "same") g.same.push(s);
    else g.pending.push(s);
  }
  g.changed.sort((a, b) => (b.visual?.share ?? 0) - (a.visual?.share ?? 0));
  return g;
}

/** The badge a map screen shows: the first feature still open whose capture differs from the repository's, or is new. */
export function openChange(changes: ScreenChange[] | undefined): (ScreenChange & { visual: VisualBadge }) | null {
  const found = (changes ?? []).find((c) => !c.shipped && c.visual && c.visual.kind !== "same");
  return found?.visual ? (found as ScreenChange & { visual: VisualBadge }) : null;
}
