import type { Hotspot, ProtoFrame, ProtoLink, Prototype } from "@threadline/api-client";

export type Spot = { screen: number; journey: number; frame: number; data: ProtoFrame; count: number };

/** Every frame in order: screens as on the map, then their journeys, then the steps. */
export function flatten(p: Prototype): Spot[] {
  return p.screens.flatMap((s, si) => s.journeys.flatMap((j, ji) => j.frames.map((data, fi) => ({ screen: si, journey: ji, frame: fi, data, count: j.frames.length }))));
}

export function journeyStart(spots: Spot[], screen: number, journey: number): number {
  return spots.findIndex((s) => s.screen === screen && s.journey === journey);
}

/** Where the viewer is: a frame index, or past the last frame. `back` holds where it was before each move. */
export type Nav = { at: number; ended: boolean; back: Array<number | "end"> };

export const startNav: Nav = { at: 0, ended: false, back: [] };

export function goTo(nav: Nav, to: number, total: number): Nav {
  if (to < 0 || to >= total || (to === nav.at && !nav.ended)) return nav;
  return { at: to, ended: false, back: [...nav.back, nav.ended ? "end" : nav.at] };
}

export function goNext(nav: Nav, total: number): Nav {
  if (nav.ended || total === 0) return nav;
  if (nav.at + 1 < total) return goTo(nav, nav.at + 1, total);
  return { at: nav.at, ended: true, back: [...nav.back, nav.at] };
}

export function goPrev(nav: Nav, total: number): Nav {
  return nav.ended ? goBack(nav) : goTo(nav, nav.at - 1, total);
}

export function goBack(nav: Nav): Nav {
  const was = nav.back[nav.back.length - 1];
  if (was === undefined) return nav;
  const back = nav.back.slice(0, -1);
  return was === "end" ? { at: nav.at, ended: true, back } : { at: was, ended: false, back };
}

export function inside(h: Hotspot, x: number, y: number): boolean {
  return x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h;
}

/** The first frame of a screen's first journey, or -1 when the screen has none. */
export function screenStart(spots: Spot[], p: Prototype | undefined, screen: string): number {
  const si = p?.screens.findIndex((s) => s.id === screen) ?? -1;
  return si < 0 ? -1 : spots.findIndex((s) => s.screen === si);
}

/** The screens a journey went to from this one, and the ones it came from. */
export function linksOf(p: Prototype, screen: string): { out: ProtoLink[]; in: ProtoLink[] } {
  return { out: p.links.filter((l) => l.from === screen), in: p.links.filter((l) => l.to === screen) };
}
