import type { DocEntry, FeatureView, MapView, ScreenView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { buildIa, docKind, passes, specScreens, specSection, NO_FILTERS } from "./model";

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
const doc = (path: string): DocEntry => ({ path, title: path, changed_ms: null });

describe("specScreens", () => {
  it("matches names, ids and routes, and keeps new screens apart", () => {
    const spec = "Slots\n\n## Screens\n- Checkout\n- cart (/cart)\n- New: Delivery slots\n- Nowhere\n\n## Risks\n- Slow feed";
    const refs = map.map.areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name })));
    expect(specScreens(spec, refs)).toEqual({ ids: ["checkout", "cart"], fresh: ["Delivery slots", "Nowhere"] });
    expect(specSection(spec, "Risks")).toEqual(["Slow feed"]);
    expect(specSection("A\n\n## Done when\n- \n", "done when")).toEqual([]);
  });
});

describe("buildIa", () => {
  it("files features, designs and docs under the map's screens", () => {
    const features = [feature("FEAT-1", "Cards\n\n## Screens\n- Checkout"), feature("FEAT-2", "Coupons"), feature("FEAT-3", "Search ideas")];
    const library = [design("save-cards", "FEAT-1"), design("coupons", "FEAT-2"), design("search-ideas", "FEAT-3")];
    const docs = [doc("docs/features/FEAT-1.md"), doc("docs/architecture.md"), doc("docs/design/cart.md"), doc("notes/ideas.md"), doc("CHANGELOG.md")];
    const ia = buildIa({ map, features, library, docs, filed: { "doc:notes/ideas.md": "kind:product" } });
    expect(ia.areas.map((a) => a.screens.map((s) => s.id))).toEqual([["product"], ["cart", "checkout"]]);
    expect(ia.screen("checkout")?.features.map((f) => f.id)).toEqual(["FEAT-1"]);
    expect(ia.screen("cart")?.features.map((f) => f.id)).toEqual(["FEAT-2"]);
    expect(ia.screen("checkout")?.designs.map((d) => d.screen)).toEqual(["save-cards"]);
    expect(ia.unsorted.features.map((f) => f.id)).toEqual(["FEAT-3"]);
    expect(ia.unsorted.designs.map((d) => d.screen)).toEqual(["search-ideas"]);
    expect(ia.docs.find((d) => d.path === "docs/features/FEAT-1.md")).toMatchObject({ kind: "product", screen: "checkout", feature: "FEAT-1" });
    expect(ia.docs.find((d) => d.path === "docs/design/cart.md")).toMatchObject({ kind: "design", screen: "cart" });
    expect(ia.unsorted.docs).toEqual([]);
    const filed = buildIa({ map, features, library, docs, filed: { "FEAT-3": "screen:product" } });
    expect(filed.screensOf("FEAT-3")).toEqual(["product"]);
    expect(filed.unsorted.docs.map((d) => d.path)).toEqual(["notes/ideas.md"]);
  });

  it("knows doc kinds from their paths", () => {
    expect(docKind("CHANGELOG.md", {})).toBe("changelog");
    expect(docKind("threadline/map-changelog.md", {})).toBe("changelog");
    expect(docKind("docs/features/FEAT-3.md", {})).toBe("product");
    expect(docKind("docs/runbooks/deploy.md", {})).toBe("engineering");
    expect(docKind("README.md", {})).toBe("engineering");
    expect(docKind("docs/decisions/0007-payments.md", {})).toBe("product");
    expect(docKind("docs/design/system.md", {})).toBe("design");
    expect(docKind("notes/ideas.md", {})).toBeNull();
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
