import type { KnotState } from "@threadline/ui";
import type { ReadyItem, ReadyNote, ReadySettings, ReadyView } from "@threadline/api-client";

/** The ring an item shows. */
export function ringOf(item: ReadyItem): KnotState {
  switch (item.status) {
    case "ready":
      return "done";
    case "starting":
      return "active";
    case "needs_you":
      return "needs_you";
    case "failed":
      return "failed";
    case "waiting":
      return "waiting";
  }
}

/** How far a starting item is through its wait, for the ring's fill. */
export function progressOf(item: ReadyItem, now: number): number {
  if (item.status !== "starting" || item.started_ms === null || item.wait_s <= 0) return 0;
  return Math.min(0.95, Math.max(0.05, (now - item.started_ms) / (item.wait_s * 1000)));
}

/** Items first that need the person, then what is going, then what is done. */
export function sorted(items: ReadyItem[]): ReadyItem[] {
  const rank: Record<ReadyItem["status"], number> = { needs_you: 0, failed: 1, starting: 2, waiting: 3, ready: 4 };
  return items.map((item, i) => ({ item, i })).sort((a, b) => rank[a.item.status] - rank[b.item.status] || a.i - b.i).map((x) => x.item);
}

/** What saying yes covers: the items that ask first and haven't been answered. */
export function asking(view: ReadyView): ReadyItem[] {
  return view.items.filter((i) => i.status === "needs_you" && i.consent && i.command !== null && !view.consented);
}

/** Items nothing here can fix: the person does them by hand, then tries again. */
export function byHand(view: ReadyView): ReadyItem[] {
  return view.items.filter((i) => i.status === "needs_you" && (i.command === null || (!i.consent && !view.consented)));
}

/** The panel belongs here: a feature's checks show only their own goals, the map shows every other one. */
export function showsHere(view: ReadyView | null | undefined, feature: string | null): view is ReadyView {
  if (!view) return false;
  const g = view.goal;
  const owner = g.kind === "feature" ? g.feature : g.kind === "again" ? g.feature : null;
  return owner === feature;
}

/** What "Don't ask again" turns on for the items being asked about; null when none of them can be left to a setting. */
export function dontAskAgain(items: ReadyItem[], now: ReadySettings): ReadySettings | null {
  const fix = items.some((i) => i.ask === "fix");
  const install = items.some((i) => i.ask === "install");
  if (!fix && !install) return null;
  return { fix_without_asking: now.fix_without_asking || fix, install_without_asking: now.install_without_asking || install };
}

/** Notes the person hasn't put away yet: everything after the last one they saw. */
export function unseen(notes: ReadyNote[], seenAt: number): ReadyNote[] {
  return notes.filter((n) => n.at_ms > seenAt);
}
