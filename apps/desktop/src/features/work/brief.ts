import type { FeatureView, Finished, MapUpdate, MapView, RepoInfo } from "@threadline/api-client";
import { create } from "zustand";
import { rowsOf, type WorkRow } from "./model";

export type Change =
  | { kind: "finished"; key: string; repo: RepoInfo; item: Finished; at: number }
  | { kind: "moved"; key: string; repo: RepoInfo; f: FeatureView; at: number }
  | { kind: "map"; key: string; repo: RepoInfo; update: MapUpdate; at: number };

export type Loaded<T> = { repo: RepoInfo; data: T | undefined };

export type BriefData = { needs: WorkRow[]; blocked: WorkRow[]; changes: Change[] };

const RANK: Record<string, number> = { decide: 0, ready: 1, approve: 2 };

/** What waits on you first: questions, then ready to ship, then approvals; oldest wait first inside each. */
export function rankNeeds(rows: WorkRow[]): WorkRow[] {
  return [...rows].sort((a, b) => (RANK[a.need?.kind ?? ""] ?? 3) - (RANK[b.need?.kind ?? ""] ?? 3) || a.f.updated_ms - b.f.updated_ms);
}

export function briefOf(features: Loaded<FeatureView[]>[], finished: Loaded<Finished[]>[], maps: Loaded<MapView>[], since: number): BriefData {
  const rows = features.flatMap((l) => (l.data ? rowsOf(l.repo, l.data) : [])).filter((r) => r.f.group !== "shipped" && !r.f.automation);
  const blocked = rows.filter((r) => r.need?.kind === "failed" || (r.f.paused && !r.f.last_run?.running));
  const blockedIds = new Set(blocked.map((r) => `${r.repo.path}#${r.f.id}`));
  const needs = rankNeeds(rows.filter((r) => r.need && !blockedIds.has(`${r.repo.path}#${r.f.id}`)));
  const shown = new Set([...needs, ...blocked].map((r) => `${r.repo.path}#${r.f.id}`));

  const changes: Change[] = [];
  const touched = new Set<string>();
  for (const l of finished)
    for (const item of l.data ?? [])
      if (item.at_ms > since) {
        changes.push({ kind: "finished", key: `${l.repo.path}#${item.key}`, repo: l.repo, item, at: item.at_ms });
        if (item.feature) touched.add(`${l.repo.path}#${item.feature}`);
      }
  for (const l of maps)
    for (const update of l.data?.living.updates ?? [])
      if (!update.undone && update.at_ms > since && update.changes.length > 0) changes.push({ kind: "map", key: `${l.repo.path}#map-${update.id}`, repo: l.repo, update, at: update.at_ms });
  for (const l of features)
    for (const f of l.data ?? []) {
      const key = `${l.repo.path}#${f.id}`;
      if (f.updated_ms > since && !touched.has(key) && !shown.has(key) && !f.automation) changes.push({ kind: "moved", key: `${key}#moved`, repo: l.repo, f, at: f.updated_ms });
    }
  changes.sort((a, b) => b.at - a.at);
  return { needs, blocked, changes };
}

const KEY = "threadline.brief.seen";
const DAY = 24 * 60 * 60 * 1000;

function load(): number {
  const n = Number(localStorage.getItem(KEY));
  return Number.isFinite(n) && n > 0 ? n : Date.now() - DAY;
}

/** When you last marked the Brief seen; a first look covers the last day. */
export const useBriefSeen = create<{ seen: number; markSeen: (at?: number) => void }>((set) => ({
  seen: load(),
  markSeen: (at = Date.now()) => {
    localStorage.setItem(KEY, String(at));
    set({ seen: at });
  },
}));
