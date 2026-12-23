import type { DoneWhen, FeatureView } from "@threadline/api-client";

const NONE: DoneWhen = { items: [], met: 0, total: 0, reported: false };

/** The feature's "Done when" as the daemon settled it: the one count every screen shows. */
export function doneWhenOf(feature: FeatureView): DoneWhen {
  return feature.done_when ?? NONE;
}

/** Which kind of run wrote the report `doneWhenOf` carries: a build, or a check against the spec. Null before any report. */
export function reportedBy(feature: FeatureView): "build" | "verify" | null {
  if (!doneWhenOf(feature).reported) return null;
  return feature.progress?.purpose === "verify" ? "verify" : "build";
}
