import type { FeatureId, FeatureView, RepoInfo } from "@threadline/api-client";
import { needOf } from "../../entities/feature";
import { doneKey, type DoneItem } from "./model";

/** One finished feature to review: the Done items it ended with. */
export type Pack = { id: string; repo: RepoInfo; feature: FeatureId; title: string; at_ms: number; keys: string[]; unread: boolean; url: string | null };

export const packId = (repo: string, feature: string) => `${repo}|${feature}`;

/** Finished features from the Done inbox, one pack each, newest first. */
export function packsOf(items: DoneItem[], unread: (d: DoneItem) => boolean): Pack[] {
  const by = new Map<string, Pack>();
  for (const d of items) {
    const feature = d.item.feature;
    if (!feature) continue;
    const id = packId(d.repo.path, feature);
    const key = doneKey(d.repo.path, d.item);
    const p = by.get(id);
    if (!p) {
      by.set(id, { id, repo: d.repo, feature, title: d.item.title, at_ms: d.item.at_ms, keys: [key], unread: unread(d), url: d.item.url });
      continue;
    }
    p.keys.push(key);
    p.unread ||= unread(d);
    if (d.item.at_ms > p.at_ms) p.at_ms = d.item.at_ms;
    p.url ??= d.item.url;
  }
  return [...by.values()].sort((a, b) => b.at_ms - a.at_ms);
}

/** What Approve does, following the ship flow: open the pull request when the feature is ready to ship, else mark it reviewed. */
export function approveKind(f: FeatureView | undefined): "ship" | "review" {
  return f && needOf(f)?.kind === "ready" ? "ship" : "review";
}

/** The pack beside the current one, staying at the ends. */
export function besidePack(list: Pack[], current: string | null, by: 1 | -1): string | null {
  if (list.length === 0) return null;
  const at = list.findIndex((p) => p.id === current);
  if (at < 0) return list[0]?.id ?? null;
  return list[Math.max(0, Math.min(list.length - 1, at + by))]?.id ?? null;
}

/** Where to go after a pack leaves the list: the next one, else the one before. */
export function afterPack(list: Pack[], gone: string[]): string | null {
  const at = list.findIndex((p) => gone.includes(p.id));
  const left = list.filter((p) => !gone.includes(p.id));
  if (left.length === 0) return null;
  return (left[Math.max(0, Math.min(left.length - 1, at))] ?? left[0])?.id ?? null;
}
