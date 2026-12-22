import { beforeEach, describe, expect, it } from "vitest";
import code from "../../../../../crates/tl-core/src/anchor.js?raw";

type Found = { source: string | null; component: string | null };
type Anchor = {
  selector: (el: Element) => string;
  describe: (el: Element) => { selector: string; tag: string; text: string; url: string };
  find: (selector: string, text: string, tag?: string) => Element | null;
  locate: (list: { id: number; selector: string; text: string; tag: string }[]) => { id: number; rect: unknown }[];
  source: (el: Element) => Promise<Found>;
  original: (map: unknown, line: number, column: number) => { file: string; line: number } | null;
  frames: (stack: string) => { url: string; line: number; column: number }[];
  mapUrl: (code: string) => string | null;
};

function anchor(): Anchor {
  const w = window as unknown as { __threadlineAnchor?: Anchor };
  if (!w.__threadlineAnchor) new Function(code)();
  return w.__threadlineAnchor!;
}

const page = (html: string) => {
  document.body.innerHTML = html;
};

beforeEach(() => page(""));

describe("naming an element", () => {
  it("stops at a unique id and counts same-tag siblings", () => {
    page(`<main id="cart"><ul><li class="row">Milk</li><li class="row">Eggs</li></ul><button class="pay primary x12345">Pay now</button></main>`);
    const a = anchor();
    expect(a.selector(document.querySelectorAll("li")[1]!)).toBe("#cart > ul > li.row:nth-of-type(2)");
    expect(a.selector(document.querySelector("button")!)).toBe("#cart > button.pay.primary");
    expect(document.querySelector(a.selector(document.querySelectorAll("li")[1]!))?.textContent).toBe("Eggs");
  });

  it("prefers a test id and skips generated ids and class names", () => {
    page(`<div id="radix-123456"><span class="css-1x2y3z label">Total</span><a data-testid="checkout-link" href="/pay">Go</a></div>`);
    const a = anchor();
    expect(a.selector(document.querySelector("a")!)).toBe('[data-testid="checkout-link"]');
    expect(a.selector(document.querySelector("span")!)).toBe("div > span.label");
  });

  it("describes what was clicked", () => {
    page(`<button id="save">  Save\n changes </button>`);
    const d = anchor().describe(document.querySelector("button")!);
    expect(d).toMatchObject({ selector: "#save", tag: "button", text: "Save changes" });
    expect(d.url).toBe(location.href);
  });
});

describe("finding it again", () => {
  it("uses the selector while it still names the same thing", () => {
    page(`<ul><li>Milk</li><li>Eggs</li></ul>`);
    expect(anchor().find("ul > li:nth-of-type(2)", "Eggs", "li")?.textContent).toBe("Eggs");
  });

  it("follows the words when the list was reordered", () => {
    page(`<ul><li>Bread</li><li>Milk</li><li>Eggs</li></ul>`);
    expect(anchor().find("ul > li:nth-of-type(2)", "Eggs", "li")?.textContent).toBe("Eggs");
  });

  it("keeps the place when the words changed and nothing else has them", () => {
    page(`<header><button class="count">Cart: 3 items</button></header>`);
    expect(anchor().find("header > button.count", "Cart: 0 items", "button")?.textContent).toBe("Cart: 3 items");
  });

  it("gives nothing when the element is gone", () => {
    page(`<p>Empty</p>`);
    const a = anchor();
    expect(a.find("#total", "Total", "span")).toBeNull();
    expect(a.find("ul > li[", "", "li")).toBeNull();
    expect(a.locate([{ id: 4, selector: "#total", text: "Total", tag: "span" }])).toEqual([{ id: 4, rect: null }]);
  });
});

describe("the source file", () => {
  it("reads what build tools leave on the element or above it", async () => {
    page(`<section data-component="CartSummary" data-source-file="src/Cart.tsx" data-source-line="42"><button>Pay</button></section>`);
    expect(await anchor().source(document.querySelector("button")!)).toEqual({ source: "src/Cart.tsx:42", component: "CartSummary" });
    page(`<div data-inspector-relative-path="src/App.tsx" data-inspector-line="7"><i>x</i></div>`);
    expect((await anchor().source(document.querySelector("i")!)).source).toBe("src/App.tsx:7");
    page(`<div data-v-inspector="src/pages/Home.vue:12:3"><i>x</i></div>`);
    expect((await anchor().source(document.querySelector("i")!)).source).toBe("src/pages/Home.vue:12:3");
  });

  it("reads React's record of where the element was written", async () => {
    page(`<div><button>Pay</button></div>`);
    const button = document.querySelector("button")!;
    function CartSummary() {}
    const owner = { type: CartSummary, _debugSource: null, return: null };
    (button as unknown as Record<string, unknown>)["__reactFiber$abc"] = { type: "button", _debugSource: { fileName: "/work/shop/src/Cart.tsx", lineNumber: 42 }, _debugOwner: owner, return: null };
    expect(await anchor().source(button)).toEqual({ source: "/work/shop/src/Cart.tsx:42", component: "CartSummary" });
  });

  it("falls back to the stack React 19 keeps, skipping library frames", async () => {
    page(`<button>Pay</button>`);
    const button = document.querySelector("button")!;
    const stack = "Error: react-stack-top-frame\n    at exports.jsxDEV (http://localhost:5173/node_modules/.vite/deps/react_jsx-dev-runtime.js?v=1:250:16)\n    at Cart (webpack-internal:///./src/Cart.tsx:18:9)";
    (button as unknown as Record<string, unknown>)["__reactFiber$abc"] = { type: "button", _debugStack: { stack }, return: null };
    expect(anchor().frames(stack)).toEqual([{ url: "webpack-internal:///./src/Cart.tsx", line: 18, column: 9 }]);
    expect((await anchor().source(button)).source).toBe("webpack-internal:///./src/Cart.tsx:18");
  });

  it("gives nothing for a plain page", async () => {
    page(`<button>Pay</button>`);
    expect(await anchor().source(document.querySelector("button")!)).toEqual({ source: null, component: null });
  });
});

describe("source maps", () => {
  const map = { version: 3, sources: ["../src/Cart.tsx", "../src/Total.tsx"], sourceRoot: "", mappings: "AAAA;AACA,IAAI;;ACDJ,KAAK" };

  it("maps a built line and column to where it was written", () => {
    const a = anchor();
    expect(a.original(map, 1, 1)).toEqual({ file: "../src/Cart.tsx", line: 1 });
    expect(a.original(map, 2, 1)).toEqual({ file: "../src/Cart.tsx", line: 2 });
    expect(a.original(map, 2, 9)).toEqual({ file: "../src/Cart.tsx", line: 2 });
    expect(a.original(map, 4, 7)).toEqual({ file: "../src/Total.tsx", line: 1 });
  });

  it("gives nothing for a line with no mapping or a broken map", () => {
    const a = anchor();
    expect(a.original(map, 3, 1)).toBeNull();
    expect(a.original(map, 40, 1)).toBeNull();
    expect(a.original({ mappings: 3 }, 1, 1)).toBeNull();
    expect(a.original(null, 1, 1)).toBeNull();
  });

  it("finds the map a script names last", () => {
    const a = anchor();
    expect(a.mapUrl("var x = 1;\n//# sourceMappingURL=first.js.map\nvar y;\n//# sourceMappingURL=data:application/json;base64,e30=\n")).toBe("data:application/json;base64,e30=");
    expect(a.mapUrl("var x = 1;")).toBeNull();
  });
});
