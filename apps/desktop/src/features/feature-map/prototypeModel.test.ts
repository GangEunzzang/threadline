import type { ProtoFrame, Prototype } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { flatten, goBack, goNext, goPrev, goTo, inside, journeyStart, linksOf, screenStart, startNav } from "./prototypeModel";

const frame = (name: string): ProtoFrame => ({ run: "r", screenshot: `${name}.png`, name, detail: "", hotspot: null, go: null });
const proto: Prototype = {
  missing: [],
  links: [{ from: "home", to: "cart", via: "Open the bag" }],
  screens: [
    { id: "cart", name: "Cart", area: "Shop", route: "/cart", started_ms: 0, journeys: [{ name: "Adds", frames: [frame("a1"), frame("a2")] }, { name: "Pays", frames: [frame("p1")] }] },
    { id: "home", name: "Home", area: "Shop", route: "/", started_ms: 0, journeys: [{ name: "Opens", frames: [frame("h1")] }] },
  ],
};

describe("prototype navigation", () => {
  const spots = flatten(proto);

  it("lists every frame in map order", () => {
    expect(spots.map((s) => s.data.name)).toEqual(["a1", "a2", "p1", "h1"]);
    expect(spots[1]).toMatchObject({ screen: 0, journey: 0, frame: 1, count: 2 });
    expect(journeyStart(spots, 1, 0)).toBe(3);
    expect(flatten({ screens: [], missing: [], links: [] })).toEqual([]);
  });

  it("finds where a screen starts and which screens link to it", () => {
    expect(screenStart(spots, proto, "home")).toBe(3);
    expect(screenStart(spots, proto, "nowhere")).toBe(-1);
    expect(linksOf(proto, "cart")).toEqual({ out: [], in: [{ from: "home", to: "cart", via: "Open the bag" }] });
  });

  it("goes on, ends after the last frame, and goes back the way it came", () => {
    let nav = goTo(startNav, 3, spots.length);
    expect(nav.at).toBe(3);
    nav = goNext(nav, spots.length);
    expect(nav.ended).toBe(true);
    expect(goNext(nav, spots.length)).toBe(nav);
    nav = goTo(nav, 0, spots.length);
    expect(nav).toMatchObject({ at: 0, ended: false });
    nav = goBack(nav);
    expect(nav.ended).toBe(true);
    nav = goPrev(nav, spots.length);
    expect(nav).toMatchObject({ at: 3, ended: false });
    nav = goBack(nav);
    expect(nav).toMatchObject({ at: 0, ended: false, back: [] });
    expect(goBack(nav)).toBe(nav);
    expect(goPrev(nav, spots.length)).toBe(nav);
  });

  it("knows a tap inside a hotspot", () => {
    const h = { x: 0.1, y: 0.2, w: 0.3, h: 0.1 };
    expect(inside(h, 0.2, 0.25)).toBe(true);
    expect(inside(h, 0.5, 0.25)).toBe(false);
  });
});
