import { describe, expect, it } from "vitest";
import { baseName, createEdit, deleteEdit, layerName, LOCK_ATTR, moveEdit, restoreEdit, selectorOf, shown, styleEdit, styleEdits, textEdit } from "./describe";
import { align, distribute, dropSlot, fitView, flowOf, resize, snap, zoomAt } from "./geometry";
import { canRedo, canUndo, current, editsOf, mergeEdits, push, redo, start, undo, type Entry } from "./history";
import { alignPatch, movePatch, resizePatch, type BoxInfo } from "./layout";
import { layerOrder, layerRows, pathTo } from "./layers";
import { childSelection, parentSelection, sameParent, siblingSelection, tidy, toggle } from "./selection";
import { attrOf, bodyOf, duplicateNodes, el, elements, insertNodes, moveNodes, nodesFrom, parseDesign, plainText, removeNode, serialise, setAttr, setPlainText, setText, sound, unwrapNode, wrapNodes, type Doc, type ElNode } from "./source";
import { inlineValue, parseStyle, patchStyle, setStyle } from "./style";
import { cssFor, designTokens, lengthPx, matchToken, nearestToken, offSystem, parseColor, tokensFor, toHex, type DesignToken } from "./tokens";

const SHOP = `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>B · Calendar</title><meta name="threadline:covers" content="1,3"><style>
*{box-sizing:border-box}body{margin:0;font:14px/1.5 -apple-system,sans-serif}
:root{--accent:#2f5d50;--space-5:24px}
.btn{display:inline-flex;height:42px;padding:0 20px;border-radius:10px;background:#2f5d50;color:#fff}
.card{background:#fff;border:1px solid #e8e6e1;border-radius:14px;padding:20px}
</style></head><body><header class="top"><a class="logo"><i></i>Northwind</a><nav class="nav"><b>Women</b><a>Men</a><a>Home</a></nav></header>
<div class="wrap"><h1>Checkout</h1><div class="two"><section class="card"><h2>Delivery address</h2><div class="field">Mina Park · 88 Harbour Street</div></section>
<aside class="card"><h2>Order summary</h2><div class="row between" style="padding:6px 0"><span class="muted">Subtotal</span><span>$214</span></div><a class="btn" style="width:100%">Pay</a></aside></div></div></body></html>
`;

const MESSY = `<!-- drafted by an agent -->
<HTML>
<head>
  <title>Messy &amp; real</title>
  <style>
    .Hero { display: flex; gap: 12px }
    @media (max-width: 600px) { .Hero { flex-direction: column } }
  </style>
  <script>document.write("<div id='never'>runs</div>")</script>
</head>
<BODY class=page data-x='a "quoted" value'>
  <div class="Hero" STYLE="color:red;background:url('a;b.png') ; margin-top:10px;">
    <img src=hero.png alt="A &quot;hero&quot;">
    <p>First<br>Second &amp; third</p>
    <ul>
      <li>One
      <li>Two
    </ul>
    <svg viewBox="0 0 10 10"><path d="M0 0L10 10"/></svg>
    <select><option>a<option>b</select>
    <table><tr><td>cell</td></tr></table>
    <button onclick="alert(1)" disabled>Pay</button>
  </div>
</BODY>
</HTML>
`;

const byTag = (doc: Doc, tag: string, nth = 0): ElNode => {
  const found: ElNode[] = [];
  const walk = (n: ElNode) => {
    if (n.tag === tag) found.push(n);
    elements(n).forEach(walk);
  };
  doc.children.forEach((c) => c.kind === "el" && walk(c));
  const hit = found[nth];
  if (!hit) throw new Error(`no ${tag} #${nth}`);
  return hit;
};

describe("design source", () => {
  it("writes an untouched design back byte for byte", () => {
    for (const html of [SHOP, MESSY, "<p>bare", "<title>t</title><div>x</div>\n", "<!doctype html>\n<html>\n<body>\n  <main>\n    <p>a</p>\n  </main>\n</body>\n</html>", "<div>a</div></body></html>\r\n", ""]) {
      const doc = parseDesign(html);
      expect(serialise(doc)).toBe(html);
      expect(doc.normalised).toBe(false);
    }
  });

  it("rewrites markup it can't place once, and that form is stable", () => {
    const doc = parseDesign("<table><tr><td>a</td></tr>stray<tr><td>b</td></tr></table><b><p>x</b>y</p>");
    expect(doc.normalised).toBe(true);
    const html = serialise(doc);
    expect(html).toContain("stray<table>");
    const again = parseDesign(html);
    expect(again.normalised).toBe(false);
    expect(serialise(again)).toBe(html);
  });

  it("changes only the attribute it was asked to change", () => {
    const doc = parseDesign(MESSY);
    const hero = byTag(doc, "div");
    const out = serialise(setAttr(doc, hero.id, "class", "Hero wide"));
    expect(out).toBe(MESSY.replace('class="Hero"', 'class="Hero wide"'));
    const body = bodyOf(doc)!;
    expect(serialise(setAttr(doc, body.id, "data-x", null))).toBe(MESSY.replace(` data-x='a "quoted" value'`, ""));
    expect(serialise(setAttr(doc, body.id, "data-y", 'say "hi" & go'))).toBe(MESSY.replace(`value'>`, `value' data-y="say &quot;hi&quot; &amp; go">`));
    expect(setAttr(doc, hero.id, "class", "Hero")).toBe(doc);
    expect(serialise(setStyle(doc, hero.id, { color: "blue" }))).toContain(`STYLE="color:blue;background:url('a;b.png') ; margin-top:10px;"`);
  });

  it("gives an implied element a start tag when it first needs an attribute", () => {
    const doc = parseDesign("<title>t</title><div>x</div>");
    const body = bodyOf(doc)!;
    expect(body.lead).toBe("");
    const out = serialise(setAttr(doc, body.id, "style", "margin: 0"));
    expect(out).toBe('<title>t</title><body style="margin: 0"><div>x</div>');
    expect(serialise(parseDesign(out))).toBe(out);
  });

  it("edits text and keeps entities right", () => {
    const doc = parseDesign(MESSY);
    const p = byTag(doc, "p");
    expect(plainText(p)).toBe("First\nSecond & third");
    const next = setPlainText(doc, p.id, "One <b> & two\nThree");
    expect(serialise(next)).toBe(MESSY.replace("<p>First<br>Second &amp; third</p>", "<p>One &lt;b&gt; &amp; two<br>Three</p>"));
    const btn = byTag(doc, "button");
    const text = btn.children[0]!;
    expect(serialise(setText(doc, text.id, "Pay now"))).toBe(MESSY.replace(">Pay</button>", ">Pay now</button>"));
    expect(serialise(setPlainText(doc, btn.id, "Pay now"))).toBe(MESSY.replace(">Pay</button>", ">Pay now</button>"));
    expect(plainText(byTag(doc, "div"))).toBeNull();
  });

  it("treats svg, select, style and script as one piece", () => {
    const doc = parseDesign(MESSY);
    expect(byTag(doc, "svg").opaque).toBe('<path d="M0 0L10 10"/>');
    expect(byTag(doc, "select").opaque).toBe("<option>a<option>b");
    expect(byTag(doc, "script").opaque).toContain("document.write");
    expect(elements(byTag(doc, "svg"))).toHaveLength(0);
  });

  it("reorders siblings and leaves the whitespace between them alone", () => {
    const doc = parseDesign(MESSY);
    const hero = byTag(doc, "div");
    const [img, p, ul] = elements(hero);
    const moved = moveNodes(doc, [ul!.id], hero.id, img!.id);
    const out = serialise(moved);
    expect(out.indexOf("<ul>")).toBeLessThan(out.indexOf("<img"));
    expect(out.length).toBe(MESSY.length);
    expect(out).toContain('">\n    <ul>\n      <li>One\n      <li>Two\n    </ul>\n    <img src=hero.png alt="A &quot;hero&quot;">\n    <p>First<br>Second &amp; third</p>\n    <svg');
    expect(elements(el(moved, hero.id)!).map((e) => e.tag).slice(0, 3)).toEqual(["ul", "img", "p"]);
    const back = moveNodes(moved, [ul!.id], hero.id, elements(hero)[3]!.id);
    expect(serialise(back)).toBe(MESSY);
    expect(moveNodes(doc, [p!.id], hero.id, ul!.id)).toBe(doc);
    const toEnd = moveNodes(doc, [img!.id], hero.id, null);
    expect(elements(el(toEnd, hero.id)!).pop()!.tag).toBe("img");
  });

  it("moves a layer into another parent, indented like its new neighbours", () => {
    const pretty = parseDesign("<main>\n  <ul>\n    <li>One</li>\n    <li>Two</li>\n  </ul>\n  <button>Pay</button>\n</main>\n");
    const list = byTag(pretty, "ul");
    const pay = byTag(pretty, "button");
    expect(serialise(moveNodes(pretty, [pay.id], list.id, null))).toBe("<main>\n  <ul>\n    <li>One</li>\n    <li>Two</li>\n    <button>Pay</button>\n  </ul>\n</main>\n");
    expect(serialise(moveNodes(pretty, [pay.id], list.id, byTag(pretty, "li").id))).toBe("<main>\n  <ul>\n    <button>Pay</button>\n    <li>One</li>\n    <li>Two</li>\n  </ul>\n</main>\n");
    const doc = parseDesign(MESSY);
    const ul = byTag(doc, "ul");
    expect(moveNodes(doc, [ul.id], byTag(doc, "li").id, null)).toBe(doc);
    expect(moveNodes(doc, [ul.id], byTag(doc, "svg").id, null)).toBe(doc);
    expect(moveNodes(doc, [ul.id], byTag(doc, "img").id, null)).toBe(doc);
  });

  it("duplicates, deletes, groups and ungroups", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    expect(attrOf(btn, "class")).toBe("btn");
    const dup = duplicateNodes(doc, [btn.id]);
    expect(serialise(dup.doc)).toBe(SHOP.replace('<a class="btn" style="width:100%">Pay</a>', '<a class="btn" style="width:100%">Pay</a><a class="btn" style="width:100%">Pay</a>'));
    expect(dup.ids).toHaveLength(1);
    expect(dup.ids[0]).not.toBe(btn.id);
    expect(serialise(removeNode(dup.doc, dup.ids[0]!))).toBe(SHOP);

    const messy = parseDesign(MESSY);
    const gone = serialise(removeNode(messy, byTag(messy, "svg").id));
    expect(gone).toContain("    </ul>\n    <select>");

    const nav = byTag(doc, "nav");
    const [women, men] = elements(nav);
    const grouped = wrapNodes(doc, [women!.id, men!.id]);
    expect(serialise(grouped.doc)).toContain('<nav class="nav"><div><b>Women</b><a>Men</a></div><a>Home</a></nav>');
    const ungrouped = unwrapNode(grouped.doc, grouped.id!);
    expect(serialise(ungrouped.doc)).toBe(SHOP);
    expect(ungrouped.ids).toEqual([women!.id, men!.id]);
    expect(wrapNodes(doc, [women!.id, btn.id]).id).toBeNull();
  });

  it("knows a move HTML would undo when the file is read back", () => {
    const doc = parseDesign("<main><p>Text</p><div>Box</div><a href=x>One</a><a href=y>Two</a></main>");
    const [p, div, one, two] = elements(byTag(doc, "main"));
    expect(sound(doc)).toBe(true);
    expect(sound(moveNodes(doc, [div!.id], p!.id, null))).toBe(false);
    expect(sound(moveNodes(doc, [two!.id], one!.id, null))).toBe(false);
    expect(sound(moveNodes(doc, [one!.id], div!.id, null))).toBe(true);
    expect(sound(wrapNodes(doc, [one!.id, two!.id]).doc)).toBe(true);
  });

  it("pastes markup as layers", () => {
    const doc = parseDesign(SHOP);
    const made = nodesFrom('<a class="btn ghost" href="#">Back</a>\n<svg><circle r="2"/></svg>');
    expect(made.map((n) => (n.kind === "el" ? n.tag : n.kind))).toEqual(["a", "svg"]);
    const nav = byTag(doc, "nav");
    const out = serialise(insertNodes(doc, nav.id, null, made));
    expect(out).toContain('<a>Home</a><a class="btn ghost" href="#">Back</a><svg><circle r="2"></circle></svg></nav>');
  });
});

describe("inline styles", () => {
  it("patches one declaration and keeps the rest as written", () => {
    const style = "color:red;background:url('a;b.png') ; margin-top:10px;";
    expect(parseStyle(style).map((d) => d.prop)).toEqual(["color", "background", "margin-top"]);
    expect(patchStyle(style, { color: "blue" })).toBe("color:blue;background:url('a;b.png') ; margin-top:10px;");
    expect(patchStyle(style, { "margin-top": null })).toBe("color:red;background:url('a;b.png') ;");
    expect(patchStyle(style, { padding: "4px" })).toBe("color:red;background:url('a;b.png') ; margin-top:10px;padding:4px;");
    expect(patchStyle("", { padding: "4px" })).toBe("padding: 4px");
    expect(patchStyle("color: red", { color: null })).toBe("");
    expect(patchStyle("color: red", { color: "blue" }, ["color"])).toBe("color: blue !important");
  });

  it("puts a longhand after the shorthand that would hide it, and a shorthand replaces its longhands", () => {
    expect(patchStyle("padding-left: 2px; padding: 8px", { "padding-left": "4px" })).toBe("padding: 8px; padding-left: 4px");
    expect(patchStyle("padding: 8px; padding-left: 2px", { "padding-left": "4px" })).toBe("padding: 8px; padding-left: 4px");
    expect(patchStyle("padding-left: 2px; color: red; padding-top: 1px", { padding: "8px" })).toBe("color: red; padding: 8px");
    expect(patchStyle("top: 1px; inset: 0", { top: "4px" })).toBe("inset: 0; top: 4px");
  });

  it("writes into the element's own style attribute", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    const next = setStyle(doc, btn.id, { padding: "var(--space-5)" });
    expect(serialise(next)).toBe(SHOP.replace('style="width:100%"', 'style="width:100%;padding:var(--space-5)"'));
    expect(inlineValue(next, btn.id, "padding")).toBe("var(--space-5)");
    expect(setStyle(doc, btn.id, { width: "100%" })).toBe(doc);
    expect(serialise(setStyle(doc, btn.id, { width: null }))).toBe(SHOP.replace(' style="width:100%"', ""));
    const h1 = byTag(doc, "h1");
    expect(serialise(setStyle(doc, h1.id, { color: "#111" }))).toBe(SHOP.replace("<h1>Checkout", '<h1 style="color: #111">Checkout'));
  });
});

const push1 = (h: ReturnType<typeof start>, doc: Doc, label: string, extra: Partial<Entry> = {}) => push(h, { doc, label, edits: [], selection: [], at: 0, ...extra });

describe("history", () => {
  it("undoes and redoes whole steps and drops undone ones on a new edit", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    const a = setPlainText(doc, btn.id, "Pay now");
    const b = setStyle(a, btn.id, { padding: "24px" });
    let h = start(doc, "Opened");
    expect(canUndo(h)).toBe(false);
    h = push1(h, a, "Text");
    h = push1(h, b, "Padding", { at: 5000 });
    expect(serialise(current(h).doc)).toContain("Pay now</a>");
    h = undo(h);
    expect(current(h).doc).toBe(a);
    h = undo(undo(h));
    expect(serialise(current(h).doc)).toBe(SHOP);
    expect(canRedo(h)).toBe(true);
    h = redo(h);
    expect(current(h).doc).toBe(a);
    h = push1(h, setStyle(a, btn.id, { color: "red" }), "Colour", { at: 9000 });
    expect(h.entries).toHaveLength(3);
    expect(canRedo(h)).toBe(false);
  });

  it("folds quick steps of one kind into one", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    let h = start(doc, "Opened");
    const edit = (before: string, after: string) => styleEdit(doc, btn.id, "left", before, after)!;
    h = push1(h, setStyle(doc, btn.id, { left: "1px" }), "Nudge", { group: "nudge", at: 100, edits: [edit("0px", "1px")] });
    h = push1(h, setStyle(doc, btn.id, { left: "2px" }), "Nudge", { group: "nudge", at: 300, edits: [edit("1px", "2px")] });
    expect(h.entries).toHaveLength(2);
    expect(editsOf(h)).toHaveLength(1);
    expect(editsOf(h)[0]!.summary).toBe("Button “Pay” left 0px → 2px");
    h = push1(h, setStyle(doc, btn.id, { left: "3px" }), "Nudge", { group: "nudge", at: 5000, edits: [edit("2px", "3px")] });
    expect(h.entries).toHaveLength(3);
    expect(editsOf(undo(h))[0]!.after).toBe("left: 2px");
  });

  it("lists edits once each, in words", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    const card = byTag(doc, "aside");
    const a = textEdit(doc, btn.id, "Pay", "Pay no")!;
    const b = textEdit(doc, btn.id, "Pay no", "Pay now")!;
    const c = styleEdit(doc, card.id, "padding", "20px", "var(--space-5, 24px)", "--space-5")!;
    const merged = mergeEdits([a, c, b]);
    expect(merged.map((e) => e.summary)).toEqual(["Card “Order summary” padding 20px → 24px (space-5)", "Button text “Pay” → “Pay now”"]);
    expect(merged[0]).toMatchObject({ selector: "body > div.wrap > div.two > aside.card", before: "padding: 20px", after: "padding: var(--space-5, 24px)", token: "--space-5" });
    expect(mergeEdits([a, textEdit(doc, btn.id, "Pay no", "Pay")!])).toEqual([]);

    const dup = duplicateNodes(doc, [btn.id]);
    const made = createEdit(dup.doc, dup.ids[0]!, "duplicated")!;
    expect(made.summary).toBe("Duplicated Button “Pay”");
    expect(mergeEdits([made, styleEdit(dup.doc, dup.ids[0]!, "width", "100%", "50%")!, deleteEdit(dup.doc, dup.ids[0]!)!])).toEqual([]);
    expect(mergeEdits([a, deleteEdit(doc, btn.id)!]).map((e) => e.summary)).toEqual(["Deleted Button “Pay”"]);

    expect(mergeEdits([a, c, restoreEdit(doc, 1, "A.r2.html", "A.html", true)])).toEqual([]);
    expect(mergeEdits([a, restoreEdit(doc, 2, "A.r3.html", "A.r2.html", false), c]).map((e) => e.summary)).toEqual(["Restored version 2", "Card “Order summary” padding 20px → 24px (space-5)"]);

    const sides = styleEdits(doc, card.id, { "padding-left": "20px", "padding-right": "20px" }, { "padding-left": "28px", "padding-right": "28px" });
    expect(sides.map((e) => `${e.summary} | ${e.after}`)).toEqual(["Card “Order summary” side padding 20px → 28px | padding-left, padding-right: 28px"]);
    expect(styleEdits(doc, card.id, { width: "100px", height: "40px" }, { width: "120px", height: "40px" }).map((e) => e.after)).toEqual(["width: 120px", "height: 40px"]);
  });
});

describe("layers and selection", () => {
  it("names layers by role, class and text", () => {
    const doc = parseDesign(SHOP);
    expect(layerName(byTag(doc, "a", 3))).toBe("Button · Pay");
    expect(layerName(byTag(doc, "aside"))).toBe("Card · Order summary");
    expect(layerName(byTag(doc, "h1"))).toBe("Heading · Checkout");
    expect(layerName(byTag(doc, "header"))).toBe("Top · Northwind");
    expect(baseName(byTag(doc, "nav"))).toBe("Nav");
    expect(layerName(byTag(doc, "span"))).toBe("Text · Subtotal");
    const named = setAttr(doc, byTag(doc, "aside").id, "data-tl-name", "Summary card");
    expect(layerName(byTag(named, "aside"))).toBe("Summary card");
    expect(shown("var(--accent)")).toBe("accent");
  });

  it("lists open layers only, with what they inherit", () => {
    const doc = parseDesign(SHOP);
    const wrap = byTag(doc, "div");
    expect(layerRows(doc, new Set()).map((r) => r.kind)).toEqual(["Top", "Wrap"]);
    const path = pathTo(doc, byTag(doc, "a", 3).id);
    expect(path[0]).toBe(wrap.id);
    const rows = layerRows(doc, new Set(path));
    expect(rows.map((r) => `${r.depth} ${r.name}`)).toEqual(["0 Top · Northwind", "0 Wrap · Checkout", "1 Heading · Checkout", "1 Two · Delivery address", "2 Card · Delivery address", "2 Card · Order summary", "3 Heading · Order summary", "3 Row · Subtotal", "3 Button · Pay"]);
    const locked = setAttr(setStyle(doc, wrap.id, { display: "none" }), wrap.id, LOCK_ATTR, "");
    const row = layerRows(locked, new Set(path)).find((r) => r.name === "Button · Pay")!;
    expect(row).toMatchObject({ hidden: true, locked: true, inherited: true });
    expect(layerOrder(doc)).toHaveLength(19);
  });

  it("moves the selection up, down and sideways", () => {
    const doc = parseDesign(SHOP);
    const btn = byTag(doc, "a", 3);
    const aside = byTag(doc, "aside");
    expect(parentSelection(doc, [btn.id])).toEqual([aside.id]);
    expect(parentSelection(doc, [byTag(doc, "header").id])).toEqual([]);
    expect(childSelection(doc, [aside.id])).toEqual([byTag(doc, "h2", 1).id]);
    expect(childSelection(doc, [btn.id])).toEqual([btn.id]);
    expect(siblingSelection(doc, [btn.id], 1)).toEqual([byTag(doc, "h2", 1).id]);
    expect(siblingSelection(doc, [btn.id], -1)).toEqual([elements(aside)[1]!.id]);
    expect(toggle(doc, [btn.id], aside.id)).toEqual([aside.id]);
    expect(toggle(doc, [btn.id], btn.id)).toEqual([]);
    expect(tidy(doc, [btn.id, 99999, btn.id])).toEqual([btn.id]);
    expect(sameParent(doc, [btn.id, byTag(doc, "h2", 1).id])).toBe(aside.id);
    expect(sameParent(doc, [btn.id, aside.id])).toBeNull();
    const locked = setAttr(doc, byTag(doc, "h2", 1).id, LOCK_ATTR, "");
    expect(childSelection(locked, [aside.id])).toEqual([elements(aside)[1]!.id]);
  });

  it("writes selectors that find one element", () => {
    const doc = parseDesign(SHOP);
    expect(selectorOf(doc, byTag(doc, "a", 2).id)).toBe("body > header.top > nav.nav > a:nth-of-type(2)");
    expect(selectorOf(doc, byTag(doc, "aside").id)).toBe("body > div.wrap > div.two > aside.card");
    const withId = setAttr(doc, byTag(doc, "div", 1).id, "id", "cols");
    expect(selectorOf(withId, byTag(withId, "aside").id)).toBe("#cols > aside.card");
    const moved = moveNodes(doc, [byTag(doc, "a", 2).id], byTag(doc, "nav").id, byTag(doc, "b").id);
    expect(moveEdit(doc, moved, byTag(doc, "a", 2).id)).toMatchObject({ summary: "Moved Link “Home” before Text “Women”", before: "child 3 of 3 in body > header.top > nav.nav", after: "child 1 of 3 in body > header.top > nav.nav" });
  });
});

const tokens: DesignToken[] = [
  { name: "--accent", value: "#2f5d50", kind: "color", source: "system" },
  { name: "--ink", value: "rgb(29, 29, 31)", kind: "color", source: "system" },
  { name: "--space-3", value: "12px", kind: "size", source: "system" },
  { name: "--space-5", value: "1.5rem", kind: "size", source: "system" },
  { name: "--radius", value: "12px", kind: "size", source: "system" },
  { name: "--text-body", value: "14px", kind: "size", source: "system" },
  { name: "--font-sans", value: "Inter, sans-serif", kind: "font", source: "system" },
];

describe("tokens", () => {
  it("reads colours and lengths", () => {
    expect(parseColor("#2F5D50")).toEqual([47, 93, 80, 1]);
    expect(parseColor("#fff8")).toEqual([255, 255, 255, 0.53]);
    expect(parseColor("rgba(0, 0, 0, 0.5)")).toEqual([0, 0, 0, 0.5]);
    expect(parseColor("rgb(29 29 31 / 50%)")).toEqual([29, 29, 31, 0.5]);
    expect(parseColor("oklch(0.5 0.1 200)")).toBeNull();
    expect(toHex([47, 93, 80, 1])).toBe("#2f5d50");
    expect(lengthPx("1.5rem")).toBe(24);
    expect(lengthPx("auto")).toBeNull();
  });

  it("offers the tokens named for the property", () => {
    expect(tokensFor("space", tokens).map((t) => t.name)).toEqual(["--space-3", "--space-5"]);
    expect(tokensFor("radius", tokens).map((t) => t.name)).toEqual(["--radius"]);
    expect(tokensFor("fontSize", tokens).map((t) => t.name)).toEqual(["--text-body"]);
    expect(tokensFor("size", tokens).map((t) => t.name)).toEqual(["--space-3", "--space-5", "--radius", "--text-body"]);
    expect(tokensFor("color", tokens)).toHaveLength(2);
    expect(tokensFor("space", tokens.filter((t) => !t.name.includes("space"))).map((t) => t.name)).toEqual(["--text-body", "--radius"]);
  });

  it("binds a value to a token by name or by value, and flags the rest", () => {
    expect(matchToken("color", undefined, "rgb(47, 93, 80)", tokens)?.name).toBe("--accent");
    expect(matchToken("space", "var(--space-5, 24px)", "24px", tokens)?.name).toBe("--space-5");
    expect(matchToken("space", undefined, "24px", tokens)?.name).toBe("--space-5");
    expect(matchToken("space", undefined, "20px", tokens)).toBeNull();
    expect(offSystem("space", undefined, "20px", tokens)).toBe(true);
    expect(offSystem("space", undefined, "0px", tokens)).toBe(false);
    expect(offSystem("color", undefined, "rgba(0, 0, 0, 0)", tokens)).toBe(false);
    expect(offSystem("color", undefined, "rgb(255, 0, 0)", tokens)).toBe(true);
    expect(offSystem("color", undefined, "rgb(255, 0, 0)", [])).toBe(false);
    expect(offSystem("shadow", undefined, "none", tokens)).toBe(false);
    expect(nearestToken("space", "20px", tokens)?.name).toBe("--space-5");
    expect(nearestToken("color", "rgb(40, 40, 40)", tokens)?.name).toBe("--ink");
    expect(cssFor(tokens[3]!, false)).toBe("var(--space-5, 1.5rem)");
    expect(cssFor(tokens[3]!, true)).toBe("var(--space-5)");
  });

  it("reads the variables a design declares", () => {
    const found = designTokens(":root{--accent:#2f5d50;--space-5:24px;--font: Inter, sans-serif}.p1{--a:#d9cbb4;--b:var(--a)}");
    expect(found.map((t) => `${t.name} ${t.kind}`)).toEqual(["--accent color", "--space-5 size", "--font font", "--a color"]);
    expect(found.every((t) => t.source === "design")).toBe(true);
  });
});

const info: BoxInfo = { position: "static", display: "block", boxSizing: "border-box", padX: 40, padY: 0, borderX: 2, borderY: 2, parentDisplay: "block", parentDirection: "row", flexGrow: 0, flexBasis: "auto", fills: true, left: 0, top: 0 };

describe("moving and sizing", () => {
  const box = { left: 100, top: 50, width: 200, height: 40 };

  it("resizes from any handle and keeps a minimum", () => {
    expect(resize(box, "se", 20, 10)).toEqual({ left: 100, top: 50, width: 220, height: 50 });
    expect(resize(box, "nw", 20, 10)).toEqual({ left: 120, top: 60, width: 180, height: 30 });
    expect(resize(box, "e", -500, 99)).toEqual({ left: 100, top: 50, width: 4, height: 40 });
    expect(resize(box, "se", 100, 0, true)).toEqual({ left: 100, top: 50, width: 300, height: 60 });
  });

  it("writes width and height, or flex-basis for an item its row stretches", () => {
    expect(resizePatch(info, box, { ...box, width: 260 }, "e")).toEqual({ width: "260px" });
    expect(resizePatch({ ...info, boxSizing: "content-box" }, box, { ...box, width: 260, height: 60 }, "se")).toEqual({ width: "218px", height: "58px" });
    const stretched = { ...info, parentDisplay: "flex", flexGrow: 1 };
    expect(resizePatch(stretched, box, { ...box, width: 260, height: 60 }, "se")).toEqual({ "flex-basis": "260px", "flex-grow": "0", height: "60px" });
    expect(resizePatch({ ...stretched, parentDirection: "column" }, box, { ...box, width: 260, height: 60 }, "se")).toEqual({ width: "260px", "flex-basis": "60px", "flex-grow": "0" });
    const free = { ...info, position: "absolute", left: 10, top: 20 };
    expect(resizePatch(free, box, resize(box, "nw", -10, -5), "nw")).toEqual({ width: "210px", height: "45px", left: "0px", top: "15px" });
    expect(movePatch(free, 12.4, 0)).toEqual({ left: "22px", right: "auto" });
  });

  it("aligns by what the layout offers", () => {
    expect(alignPatch(info, "right")).toEqual({ "margin-left": "auto", "margin-right": "0", width: "fit-content" });
    expect(alignPatch({ ...info, display: "inline-flex", fills: false }, "center")).toEqual({ "margin-left": "auto", "margin-right": "auto", display: "flex", width: "fit-content" });
    expect(alignPatch(info, "middle")).toBeNull();
    const row = { ...info, parentDisplay: "flex" };
    expect(alignPatch(row, "middle")).toEqual({ "align-self": "center" });
    expect(alignPatch(row, "right")).toEqual({ "margin-left": "auto", "margin-right": "0" });
    expect(alignPatch({ ...row, parentDirection: "column" }, "right")).toEqual({ "align-self": "flex-end" });
    expect(alignPatch({ ...info, parentDisplay: "grid" }, "center")).toEqual({ "justify-self": "center" });
  });

  it("snaps to edges and centres and reports the guide", () => {
    const other = { left: 400, top: 50, width: 100, height: 100 };
    const hit = snap({ ...box, left: 197, top: 53 }, [other], 5);
    expect(hit.dx).toBe(3);
    expect(hit.dy).toBe(-3);
    expect(hit.guides).toHaveLength(2);
    expect(snap(box, [{ left: 900, top: 900, width: 10, height: 10 }], 5)).toEqual({ dx: 0, dy: 0, guides: [] });
  });

  it("finds where a dragged layer lands", () => {
    const row = [{ left: 0, top: 0, width: 100, height: 40 }, { left: 110, top: 0, width: 100, height: 40 }, { left: 220, top: 0, width: 100, height: 40 }];
    expect(flowOf(row)).toBe("row");
    expect(dropSlot(120, 20, row, "row")).toEqual({ index: 1, line: { left: 110, top: 0, width: 0, height: 40 } });
    expect(dropSlot(400, 20, row, "row")?.index).toBe(3);
    const column = row.map((b, i) => ({ ...b, left: 0, top: i * 50 }));
    expect(flowOf(column)).toBe("column");
    expect(dropSlot(10, 80, column, "column")).toEqual({ index: 2, line: { left: 0, top: 90, width: 100, height: 0 } });
    expect(dropSlot(0, 0, [], "row")).toBeNull();
  });

  it("aligns and distributes free layers", () => {
    const boxes = [{ left: 0, top: 0, width: 10, height: 10 }, { left: 50, top: 30, width: 20, height: 10 }, { left: 200, top: 5, width: 10, height: 10 }];
    const frame = { left: 0, top: 0, width: 210, height: 40 };
    expect(align(boxes, "right", frame).map((p) => p.left)).toEqual([200, 190, 200]);
    expect(align(boxes, "middle", frame).map((p) => p.top)).toEqual([15, 15, 15]);
    expect(distribute(boxes, "x").map((p) => p.left)).toEqual([0, 95, 200]);
  });

  it("zooms about the pointer and fits the frame", () => {
    const v = zoomAt({ x: 0, y: 0, z: 1 }, 2, 100, 100);
    expect(v).toEqual({ x: -100, y: -100, z: 2 });
    expect(zoomAt(v, 100, 0, 0).z).toBe(4);
    const fit = fitView(1280, 800, 800, 600);
    expect(fit.z).toBeCloseTo(0.55);
    expect(fit.x).toBeCloseTo(48);
    expect(fitView(200, 100, 800, 600).z).toBe(1);
  });
});
