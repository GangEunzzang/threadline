import type { DocEntry, FeatureView, MapView, ScreenView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { buildIa, passes, saysNoScreens, specScreens, specSection, NO_FILTERS } from "./model";

const map = {
  exists: true,
  map: {
    areas: [
      { name: "Storefront", screens: [{ id: "product", name: "Product", route: "/products/[id]", files: [], journeys: [] }] },
      { name: "Checkout", screens: [{ id: "cart", name: "Cart", route: "/cart", files: [], journeys: [] }, { id: "checkout", name: "Checkout", route: "/checkout", files: [], journeys: [] }] },
    ],
  },
  screens: [{ id: "cart", health: "changing", changed_by: [{ feature: "FEAT-2", title: "Coupons", shipped: false }], last_run: null, latest: null, running: null }],
  queue: {},
} as unknown as MapView;

const feature = (id: string, spec: string) => ({ id, title: spec.split("\n")[0], spec, updated_ms: 0, group: "active" }) as unknown as FeatureView;
const design = (screen: string, feature: string) => ({ screen, title: screen, status: "in_design", latest: { feature, at_ms: 0 }, versions: [{ feature, at_ms: 0 }] }) as unknown as ScreenView;
const doc = (path: string, more: Partial<DocEntry> = {}): DocEntry => ({ path, title: path, changed_ms: null, kind: "guide", summary: "", areas: [], screens: [], features: [], refs: [], stale: null, dup_of: null, placed: "rules", obsolete: false, purpose: null, purpose_reason: "", purpose_placed: "rules", stale_pins: 0, generated: false, ...more });

describe("specScreens", () => {
  it("matches names, ids and routes, and keeps new screens apart", () => {
    const spec = "Slots\n\n## Screens\n- Checkout\n- cart (/cart)\n- New: Delivery slots\n- Nowhere\n\n## Risks\n- Slow feed";
    const refs = map.map.areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name })));
    expect(specScreens(spec, refs)).toEqual({ ids: ["checkout", "cart"], fresh: ["Delivery slots", "Nowhere"], unknown: [] });
    expect(specScreens(spec, [])).toEqual({ ids: [], fresh: ["Delivery slots"], unknown: ["Checkout", "cart (/cart)", "Nowhere"] });
    expect(specSection(spec, "Risks")).toEqual(["Slow feed"]);
    expect(specSection("A\n\n## Done when\n- \n", "done when")).toEqual([]);
  });
});

describe("saysNoScreens", () => {
  it("reads a line that says there are none, in English or Korean", () => {
    for (const line of ["None. This is a backend refactor.", "none", "No screens change", "N/A", "없음. 화면 변경이 없는 백엔드 작업이다.", "New: none"]) expect(saysNoScreens(line), line).toBe(true);
    for (const line of ["Notifications", "No-show list", "Nonexistent page", "Home", "New: Stock alerts"]) expect(saysNoScreens(line), line).toBe(false);
  });

  it("is not a new screen in the spec", () => {
    expect(specScreens("X\n\n## Screens\n- None. No screen changes.\n", [])).toEqual({ ids: [], fresh: [], unknown: [] });
  });
});

describe("buildIa", () => {
  it("files features, designs and docs under the map's screens", () => {
    const features = [feature("FEAT-1", "Cards\n\n## Screens\n- Checkout"), feature("FEAT-2", "Coupons"), feature("FEAT-3", "Search ideas")];
    const library = [design("save-cards", "FEAT-1"), design("coupons", "FEAT-2"), design("search-ideas", "FEAT-3")];
    const docs = [doc("docs/features/FEAT-1.md", { kind: "spec", features: ["FEAT-1"], screens: ["checkout"] }), doc("docs/architecture.md", { kind: "reference" }), doc("docs/design/cart.md", { screens: ["cart", "gone"] }), doc("notes/ideas.md", { placed: "guess" }), doc("CHANGELOG.md", { kind: "changelog" })];
    const ia = buildIa({ map, features, library, docs, filed: {} });
    expect(ia.areas.map((a) => a.screens.map((s) => s.id))).toEqual([["product"], ["cart", "checkout"]]);
    expect(ia.screen("checkout")?.features.map((f) => f.id)).toEqual(["FEAT-1"]);
    expect(ia.screen("cart")?.features.map((f) => f.id)).toEqual(["FEAT-2"]);
    expect(ia.screen("checkout")?.designs.map((d) => d.screen)).toEqual(["save-cards"]);
    expect(ia.unsorted.features.map((f) => f.id)).toEqual(["FEAT-3"]);
    expect(ia.unsorted.designs.map((d) => d.screen)).toEqual(["search-ideas"]);
    expect(ia.docs.find((d) => d.path === "docs/features/FEAT-1.md")).toMatchObject({ kind: "spec", screen: "checkout", feature: "FEAT-1" });
    expect(ia.docs.find((d) => d.path === "docs/design/cart.md")).toMatchObject({ screen: "cart" });
    expect(ia.screen("cart")?.docs.map((d) => d.path)).toEqual(["docs/design/cart.md"]);
    expect(ia.unsorted.docs.map((d) => d.path)).toEqual(["notes/ideas.md"]);
    const filed = buildIa({ map, features, library, docs, filed: { "FEAT-3": "screen:product" } });
    expect(filed.screensOf("FEAT-3")).toEqual(["product"]);
  });
});

describe("passes", () => {
  it("filters by feature, shipped state and age", () => {
    const now = 100 * 86_400_000;
    expect(passes(NO_FILTERS, { features: [], shipped: null, at: null }, now)).toBe(true);
    expect(passes({ ...NO_FILTERS, feature: "FEAT-1" }, { features: ["FEAT-2"], shipped: false, at: now }, now)).toBe(false);
    expect(passes({ ...NO_FILTERS, scope: "shipped" }, { features: [], shipped: true, at: now }, now)).toBe(true);
    expect(passes({ ...NO_FILTERS, scope: "open" }, { features: [], shipped: null, at: now }, now)).toBe(false);
    expect(passes({ ...NO_FILTERS, since: "week" }, { features: [], shipped: false, at: now - 8 * 86_400_000 }, now)).toBe(false);
  });
});
