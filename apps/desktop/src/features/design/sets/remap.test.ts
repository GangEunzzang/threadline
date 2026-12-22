import { describe, expect, it } from "vitest";
import { ownVars, remap, suggest, themed, underSet, usedVars } from "./remap";

const DESIGN = `<!doctype html><html><head><title>A</title><style>
:root { --color-brand: #4f46e5; --color-brand-hover: #4338ca; --color-text: #17181c; --color-surface: #ffffff; --radius: 12px; --radius-control: 8px; --space: 8px; --font-sans: Inter, sans-serif; }
body { color: var(--color-text); background: var(--color-surface); font-family: var(--font-sans); }
.card { border-radius: var(--radius); padding: calc(var(--space) * 2); }
.pay { background: var(--color-brand); border-radius: var( --radius-control ); }
.pay:hover { background: var(--color-brand-hover); }
</style></head><body><button class="pay" style="color: var(--color-on-brand, #fff)">Pay</button></body></html>`;

const MOBILE = [
  { name: "--color-brand", value: "#0a7d55" },
  { name: "--brand-pressed", value: "#086646" },
  { name: "--color-text", value: "#101014" },
  { name: "--paper", value: "#fdfdfb" },
  { name: "--radius", value: "20px" },
  { name: "--control-radius", value: "14px" },
  { name: "--space", value: "10px" },
  { name: "--tap", value: "44px" },
];

describe("what a design reads", () => {
  it("lists each variable once, in order, wherever it is read", () => {
    expect(usedVars(DESIGN)).toEqual(["--color-text", "--color-surface", "--font-sans", "--radius", "--space", "--color-brand", "--radius-control", "--color-brand-hover", "--color-on-brand"]);
  });
  it("knows the values the design declares itself", () => {
    const own = ownVars(DESIGN);
    expect(own["--color-brand"]).toBe("#4f46e5");
    expect(own["--radius-control"]).toBe("8px");
    expect(own["--color-on-brand"]).toBeUndefined();
  });
});

describe("remap", () => {
  const used = usedVars(DESIGN);
  const own = ownVars(DESIGN);

  it("takes the target's value for every variable it has by name", () => {
    const r = remap(used, own, MOBILE);
    expect(r.same).toEqual(["--color-text", "--radius", "--space", "--color-brand"]);
    expect(r.css).toBe(":root, body { --color-text: #101014 !important; --radius: 20px !important; --space: 10px !important; --color-brand: #0a7d55 !important; }");
  });

  it("lists what has no match, each with the closest token of the same kind", () => {
    const r = remap(used, own, MOBILE);
    expect(r.missing.map((m) => m.name)).toEqual(["--color-surface", "--font-sans", "--radius-control", "--color-brand-hover", "--color-on-brand"]);
    const of = (name: string) => r.missing.find((m) => m.name === name)!;
    expect(of("--color-surface").suggestion?.name).toBe("--paper");
    expect(of("--radius-control").suggestion?.name).toBe("--control-radius");
    expect(of("--color-brand-hover").suggestion?.name).toBe("--brand-pressed");
    expect(of("--font-sans").suggestion).toBeNull();
    expect(of("--color-on-brand").suggestion).toBeNull();
  });

  it("uses a saved pairing, and forgets one whose token is gone", () => {
    const r = remap(used, own, MOBILE, { "--color-surface": "--paper", "--radius-control": "--gone" });
    expect(r.mapped).toEqual([{ from: "--color-surface", to: "--paper" }]);
    expect(r.css).toContain("--color-surface: #fdfdfb !important;");
    expect(r.missing.map((m) => m.name)).toContain("--radius-control");
    expect(r.missing.map((m) => m.name)).not.toContain("--color-surface");
  });

  it("changes nothing for a design that reads no variables", () => {
    expect(remap([], {}, MOBILE)).toEqual({ css: "", same: [], mapped: [], missing: [] });
  });
});

describe("suggest", () => {
  it("never pairs a colour with a length", () => {
    expect(suggest("--radius-card", "8px", [{ name: "--card", value: "#ffffff" }])).toBeNull();
  });
  it("never pairs a font size with a radius, however close the numbers", () => {
    expect(suggest("--text-body", "14px", [{ name: "--control-radius", value: "14px" }, { name: "--tap", value: "44px" }])).toBeNull();
    expect(suggest("--text-body", "14px", [{ name: "--font-size-base", value: "15px" }])?.name).toBe("--font-size-base");
  });
  it("prefers a like name over a merely close value", () => {
    const target = [
      { name: "--ink-muted", value: "#5c5f6a" },
      { name: "--line", value: "#5d606b" },
    ];
    expect(suggest("--color-text-muted", "#5c5f6a", target)?.name).toBe("--ink-muted");
  });
});

describe("themed", () => {
  it("puts a theme's values over the set's own", () => {
    const view = { tokens: [{ name: "--a", value: "#fff", kind: "color" as const, group: "color" as const, uses: 0, file: "" }, { name: "--b", value: "4px", kind: "size" as const, group: "space" as const, uses: 0, file: "" }], themes: [{ name: "dark", tokens: [{ name: "--a", value: "#000" }] }] };
    expect(themed(view, "dark")).toEqual([{ name: "--a", value: "#000" }, { name: "--b", value: "4px" }]);
    expect(themed(view, null)[0]!.value).toBe("#fff");
    expect(themed(view, "nope")[0]!.value).toBe("#fff");
  });
});

describe("underSet", () => {
  it("adds the values after the design's own styles", () => {
    const out = underSet(DESIGN, ":root, body { --radius: 20px !important; }");
    expect(out.indexOf("data-tl-set")).toBeGreaterThan(out.lastIndexOf(".pay:hover"));
    expect(out.indexOf("data-tl-set")).toBeLessThan(out.indexOf("</head>"));
    expect(underSet(DESIGN, "")).toBe(DESIGN);
    expect(underSet("<p>x</p>", "a{}")).toBe("<style data-tl-set>a{}</style><p>x</p>");
  });
});
