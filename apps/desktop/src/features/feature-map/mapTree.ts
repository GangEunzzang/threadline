import type { FeatureMap, MapScreen } from "@threadline/api-client";

export type TreeRow = { screen: MapScreen; depth: number; parent: MapScreen | null };

/** An area's screens with each detail right after the screen it opens from. */
export function treeRows(screens: MapScreen[]): TreeRow[] {
  const byId = new Map(screens.map((s) => [s.id, s]));
  const children = new Map<string, MapScreen[]>();
  const roots: MapScreen[] = [];
  for (const s of screens) {
    const p = s.parent && s.parent !== s.id ? byId.get(s.parent) : undefined;
    if (p) children.set(p.id, [...(children.get(p.id) ?? []), s]);
    else roots.push(s);
  }
  const out: TreeRow[] = [];
  const seen = new Set<string>();
  const walk = (s: MapScreen, depth: number, parent: MapScreen | null) => {
    if (seen.has(s.id)) return;
    seen.add(s.id);
    out.push({ screen: s, depth, parent });
    for (const c of children.get(s.id) ?? []) walk(c, Math.min(depth + 1, 2), s);
  };
  for (const r of roots) walk(r, 0, null);
  for (const s of screens) walk(s, 0, null);
  return out;
}

const touch = (s: MapScreen): MapScreen => ({ ...s, locked: true });

export function renameScreen(map: FeatureMap, id: string, name: string): FeatureMap {
  const n = name.trim();
  if (!n) return map;
  return { areas: map.areas.map((a) => ({ ...a, screens: a.screens.map((s) => (s.id === id ? touch({ ...s, name: n }) : s)) })) };
}

/** Moves a screen, and the screens that open from it, to another area; a new name makes a new area. */
export function moveScreen(map: FeatureMap, id: string, area: string): FeatureMap {
  const to = area.trim();
  if (!to) return map;
  const all = map.areas.flatMap((a) => a.screens);
  const moving = new Set([id]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const s of all) {
      if (s.parent && moving.has(s.parent) && !moving.has(s.id)) {
        moving.add(s.id);
        grew = true;
      }
    }
  }
  const taken = all.filter((s) => moving.has(s.id)).map(touch);
  const areas = map.areas.map((a) => ({ ...a, screens: a.screens.filter((s) => !moving.has(s.id)) }));
  const target = areas.find((a) => a.name === to);
  const next = target ? areas.map((a) => (a === target ? { ...a, screens: [...a.screens, ...taken] } : a)) : [...areas, { name: to, screens: taken }];
  return { areas: next.filter((a) => a.screens.length > 0) };
}

export function renameArea(map: FeatureMap, from: string, to: string): FeatureMap {
  const n = to.trim();
  if (!n || n === from) return map;
  if (map.areas.some((a) => a.name === n)) return mergeAreas(map, from, n);
  return { areas: map.areas.map((a) => (a.name === from ? { name: n, screens: a.screens.map(touch) } : a)) };
}

/** Folds `from` into `into`: its screens go to the end of `into` and `from` goes away. */
export function mergeAreas(map: FeatureMap, from: string, into: string): FeatureMap {
  if (from === into) return map;
  const moving = map.areas.find((a) => a.name === from)?.screens ?? [];
  return {
    areas: map.areas.filter((a) => a.name !== from).map((a) => (a.name === into ? { ...a, screens: [...a.screens.map(touch), ...moving.map(touch)] } : a)),
  };
}
