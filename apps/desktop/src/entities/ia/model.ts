import type { DocEntry, FeatureMap, FeatureView, MapView, ScreenView } from "@threadline/api-client";

export type DocKind = "product" | "design" | "engineering" | "changelog";
export const KINDS: DocKind[] = ["product", "design", "engineering", "changelog"];

/** Where something was filed by hand, from `filed` in threadline/config.json. */
export type Filed = Record<string, string>;
export const docKey = (path: string) => `doc:${path}`;

export type MapScreenRef = { id: string; name: string; route: string; area: string };

export function mapScreens(map: FeatureMap | undefined): MapScreenRef[] {
  return (map?.areas ?? []).flatMap((a) => a.screens.map((s) => ({ id: s.id, name: s.name, route: s.route, area: a.name })));
}

/** The items under `## heading` in a spec, without their list markers. */
export function specSection(spec: string, heading: string): string[] {
  const want = heading.toLowerCase();
  const out: string[] = [];
  let inside = false;
  for (const line of spec.split("\n")) {
    const t = line.trim();
    if (t.startsWith("#")) {
      inside = t.replace(/^#+/, "").trim().toLowerCase() === want;
      continue;
    }
    if (!inside) continue;
    const item = t.replace(/^[-*]\s+/, "").replace(/^\[[ x]\]\s*/, "").trim();
    if (item && item !== "-" && /^[-*]\s/.test(t)) out.push(item);
  }
  return out;
}

const norm = (s: string) => s.toLowerCase().replace(/[`"']/g, "").trim();

/** The map screens a spec's "Screens" section names, and the new screens it asks for. */
export function specScreens(spec: string, screens: MapScreenRef[]): { ids: string[]; fresh: string[] } {
  const ids: string[] = [];
  const fresh: string[] = [];
  for (const raw of specSection(spec, "screens")) {
    const isNew = /^new\s*:/i.test(raw);
    const name = raw.replace(/^new\s*:\s*/i, "");
    const bare = norm(name.replace(/\(.*\)$/, "").split(/\s+[—–-]\s+/)[0] ?? name);
    const hit = screens.find((s) => norm(s.name) === bare || norm(s.id) === bare || (s.route.length > 1 && norm(name).includes(norm(s.route))));
    if (hit && !isNew) {
      if (!ids.includes(hit.id)) ids.push(hit.id);
    } else fresh.push(name);
  }
  return { ids, fresh };
}

/** A feature's screens: filed by hand first, then the ones its spec names, then the ones its changes touched. */
export function featureScreens(f: FeatureView, screens: MapScreenRef[], view: MapView | undefined, filed: Filed): string[] {
  const out: string[] = [];
  const add = (id: string | undefined) => id && screens.some((s) => s.id === id) && !out.includes(id) && out.push(id);
  const hand = filed[f.id];
  if (hand?.startsWith("screen:")) add(hand.slice(7));
  for (const id of specScreens(f.spec, screens).ids) add(id);
  for (const s of view?.screens ?? []) if (s.changed_by.some((c) => c.feature === f.id)) add(s.id);
  return out;
}

const KIND_RULES: [DocKind, RegExp][] = [
  ["changelog", /(^|\/|-)(changelog|changes|history|releases?)(\.|\/)/i],
  ["product", /(^|\/)(features|specs?|decisions?|adr|adrs|prd|product|roadmap|requirements)(\/|\.|-)/i],
  ["design", /(^|\/)(design|designs|ui|ux|brand|style|tokens)(\/|\.|-)/i],
  ["engineering", /(^|\/)(architecture|runbooks?|operations|ops|deploy|setup|contributing|api|development|readme|security|releasing)(\/|\.|-)/i],
];

export function docKind(path: string, filed: Filed): DocKind | null {
  const hand = filed[docKey(path)];
  if (hand?.startsWith("kind:")) return hand.slice(5) as DocKind;
  return KIND_RULES.find(([, re]) => re.test(path))?.[0] ?? null;
}

export type IaScreen = MapScreenRef & { features: FeatureView[]; designs: ScreenView[]; docs: DocEntry[] };
export type IaArea = { name: string; screens: IaScreen[] };
export type IaDoc = DocEntry & { kind: DocKind | null; screen: string | null; feature: string | null };

export type Ia = {
  areas: IaArea[];
  screen: (id: string) => IaScreen | undefined;
  screensOf: (feature: string) => string[];
  designScreen: (design: ScreenView) => string | null;
  docs: IaDoc[];
  unsorted: { features: FeatureView[]; designs: ScreenView[]; docs: IaDoc[] };
};

/** One tree for the whole app: area → screen → feature, taken from the map; everything else is filed under it. */
export function buildIa({ map, features, library, docs, filed }: { map: MapView | undefined; features: FeatureView[]; library: ScreenView[]; docs: DocEntry[]; filed: Filed }): Ia {
  const refs = mapScreens(map?.map);
  const of = new Map<string, string[]>();
  for (const f of features) of.set(f.id, featureScreens(f, refs, map, filed));
  const screensOf = (id: string) => of.get(id) ?? [];
  const nodes = new Map<string, IaScreen>(refs.map((r) => [r.id, { ...r, features: [], designs: [], docs: [] }]));
  const unsorted: Ia["unsorted"] = { features: [], designs: [], docs: [] };

  for (const f of features) {
    const ids = screensOf(f.id);
    if (ids.length === 0) unsorted.features.push(f);
    for (const id of ids) nodes.get(id)?.features.push(f);
  }

  const designScreen = (d: ScreenView) => {
    const hand = filed[`design:${d.screen}`];
    if (hand?.startsWith("screen:") && nodes.has(hand.slice(7))) return hand.slice(7);
    if (nodes.has(d.screen)) return d.screen;
    for (const v of d.versions) {
      const first = screensOf(v.feature)[0];
      if (first) return first;
    }
    return null;
  };
  for (const d of library) {
    const id = designScreen(d);
    if (id) nodes.get(id)?.designs.push(d);
    else unsorted.designs.push(d);
  }

  const placed: IaDoc[] = docs.map((d) => {
    const feature = /(^|\/)(FEAT-\d+)\.md$/i.exec(d.path)?.[2]?.toUpperCase() ?? null;
    const hand = filed[docKey(d.path)];
    const base = d.path.split("/").pop()?.replace(/\.(md|markdown)$/i, "").toLowerCase() ?? "";
    const screen = hand?.startsWith("screen:") ? hand.slice(7) : (feature && screensOf(feature)[0]) || (nodes.has(base) ? base : null);
    const kind = docKind(d.path, filed) ?? (feature ? "product" : screen ? "design" : null);
    return { ...d, kind, screen: screen && nodes.has(screen) ? screen : null, feature };
  });
  for (const d of placed) {
    if (d.screen) nodes.get(d.screen)?.docs.push(d);
    if (!d.kind) unsorted.docs.push(d);
  }

  const areas = (map?.map.areas ?? []).map((a) => ({ name: a.name, screens: a.screens.map((s) => nodes.get(s.id)).filter((s): s is IaScreen => !!s) }));
  return { areas, screen: (id) => nodes.get(id), screensOf, designScreen, docs: placed, unsorted };
}

export type Since = "any" | "week" | "month";
export type Scope = "all" | "open" | "shipped";
export type Filters = { feature: string | null; scope: Scope; since: Since };
export const NO_FILTERS: Filters = { feature: null, scope: "all", since: "any" };

const DAY = 86_400_000;

/** Whether something with this feature, shipped state and time passes the filters; unknown facts only pass "all". */
export function passes(f: Filters, item: { features: string[]; shipped: boolean | null; at: number | null }, now = Date.now()): boolean {
  if (f.feature && !item.features.includes(f.feature)) return false;
  if (f.scope !== "all" && (item.shipped === null || item.shipped !== (f.scope === "shipped"))) return false;
  if (f.since !== "any" && (item.at === null || now - item.at > (f.since === "week" ? 7 : 30) * DAY)) return false;
  return true;
}
