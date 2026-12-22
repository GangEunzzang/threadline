import type { DoneWhen, FeatureView } from "@threadline/api-client";

const NONE: DoneWhen = { items: [], met: 0, total: 0, reported: false };

/** The feature's "Done when" as the daemon settled it. With `only`, a report from another kind of run doesn't count. */
export function doneWhenOf(feature: FeatureView, only?: "build" | "verify"): DoneWhen {
  const all = feature.done_when ?? NONE;
  if (!only || feature.progress?.purpose === only || !all.reported) return all;
  return { ...all, met: 0, reported: false, items: all.items.map((i) => ({ ...i, status: null, note: "" })) };
}
