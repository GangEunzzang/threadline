import { describe, expect, it } from "vitest";
import { layerOrder } from "../model/layers";
import { duplicateNodes, el, elements, moveNodes, parentOf, parseDesign, plainText, removeNode, serialise, setAttr, setPlainText, sound, unwrapNode, wrapNodes, type Doc, type ElNode } from "../model/source";
import { setStyle } from "../model/style";
import { Mirror } from "./mirror";

const HTML = `<!doctype html><html><head><title>t</title><style>.a{color:red}</style></head><body><!-- note --><main class="m">
  <ul><li>One</li><li>Two</li><li>Three</li></ul>
  <p>Hello <b>bold</b> world</p>
  <svg viewBox="0 0 4 4"><path d="M0 0L4 4"/></svg>
  <button disabled>Pay</button>
</main></body></html>`;

function load(html: string): Document {
  const page = document.implementation.createHTMLDocument("");
  page.open();
  page.write(html.replace(/<\/body>\s*<\/html>\s*$/i, ""));
  page.close();
  return page;
}

const byTag = (doc: Doc, tag: string, nth = 0): ElNode => {
  const found: ElNode[] = [];
  const walk = (n: ElNode) => {
    if (n.tag === tag) found.push(n);
    elements(n).forEach(walk);
  };
  doc.children.forEach((c) => c.kind === "el" && walk(c));
  return found[nth]!;
};

/** The page after syncing must be the page a browser would build from the saved file. */
function agrees(mirror: Mirror, doc: Doc) {
  mirror.sync(doc);
  const fresh = load(serialise(doc));
  expect(mirror.page.documentElement.outerHTML).toBe(fresh.documentElement.outerHTML);
}

describe("design page mirror", () => {
  it("pairs the page with the model and refuses a page that reads differently", () => {
    const doc = parseDesign(HTML);
    const mirror = new Mirror(load(HTML));
    expect(mirror.attach(doc)).toBe(true);
    expect(mirror.el(byTag(doc, "button").id)?.textContent).toBe("Pay");
    expect(mirror.idOf(mirror.page.querySelector("b"))).toBe(byTag(doc, "b").id);
    expect(mirror.idOf(mirror.page.querySelector("path"))).toBe(byTag(doc, "svg").id);
    expect(new Mirror(load(HTML.replace("<li>Two</li>", ""))).attach(doc)).toBe(false);
  });

  it("follows every kind of edit, and undoing them", () => {
    const start = parseDesign(HTML);
    const mirror = new Mirror(load(HTML));
    mirror.attach(start);
    const ul = byTag(start, "ul");
    const [one, two, three] = elements(ul);
    const main = byTag(start, "main");
    const button = byTag(start, "button");
    const steps: Doc[] = [start];
    const push = (doc: Doc) => {
      steps.push(doc);
      agrees(mirror, doc);
    };
    push(setStyle(start, button.id, { padding: "4px 8px" }));
    push(setPlainText(steps.at(-1)!, button.id, "Pay now\nor later"));
    push(moveNodes(steps.at(-1)!, [three!.id], ul.id, one!.id));
    push(moveNodes(steps.at(-1)!, [button.id], ul.id, null));
    const grouped = wrapNodes(steps.at(-1)!, [one!.id, two!.id]);
    push(grouped.doc);
    const copied = duplicateNodes(steps.at(-1)!, [grouped.id!, byTag(start, "svg").id]);
    push(copied.doc);
    push(unwrapNode(steps.at(-1)!, copied.ids[0]!).doc);
    push(removeNode(steps.at(-1)!, byTag(start, "p").id));
    push(setAttr(steps.at(-1)!, main.id, "class", null));
    expect(mirror.page.querySelectorAll("svg path")).toHaveLength(2);
    for (const doc of [...steps].reverse()) agrees(mirror, doc);
    expect(mirror.page.documentElement.outerHTML).toBe(load(HTML).documentElement.outerHTML);
  });

  it("puts back what a live preview wrote on the page", () => {
    const doc = parseDesign(HTML);
    const mirror = new Mirror(load(HTML));
    mirror.attach(doc);
    const button = byTag(doc, "button");
    mirror.el(button.id)!.style.setProperty("width", "300px");
    mirror.sync(doc);
    expect(mirror.el(button.id)!.getAttribute("style")).toBe("width: 300px;");
    mirror.touch(button.id);
    mirror.sync(doc);
    expect(mirror.el(button.id)!.hasAttribute("style")).toBe(false);
    mirror.el(button.id)!.textContent = "typed";
    mirror.forget(button);
    mirror.sync(doc);
    expect(mirror.el(button.id)!.textContent).toBe("Pay");
  });

  it("stays equal to the saved file through 240 random edits and undos", () => {
    let seed = 20261221;
    const rand = (n: number) => {
      seed = (seed * 1103515245 + 12345) & 0x7fffffff;
      return seed % n;
    };
    const start = parseDesign(HTML);
    const mirror = new Mirror(load(HTML));
    mirror.attach(start);
    const steps: Doc[] = [start];
    let made = 0;
    for (let i = 0; i < 240; i++) {
      const doc = steps[rand(Math.min(steps.length, 6)) === 0 ? rand(steps.length) : steps.length - 1]!;
      const ids = layerOrder(doc);
      if (ids.length < 2) continue;
      const a = ids[rand(ids.length)]!;
      const b = ids[rand(ids.length)]!;
      const parent = parentOf(doc, b);
      let next = doc;
      switch (rand(8)) {
        case 0: next = setStyle(doc, a, { width: `${10 + rand(90)}px` }); break;
        case 1: if (plainText(el(doc, a)!) != null) next = setPlainText(doc, a, ["Pay", "A & B", "two\nlines", ""][rand(4)]!); break;
        case 2: if (parent) next = moveNodes(doc, [a], parent.id, b); break;
        case 3: next = moveNodes(doc, [a], b, null); break;
        case 4: next = duplicateNodes(doc, [a]).doc; break;
        case 5: if (ids.length > 6) next = removeNode(doc, a); break;
        case 6: next = wrapNodes(doc, [a]).doc; break;
        default: next = unwrapNode(doc, a).doc;
      }
      if (next === doc || !sound(next)) {
        agrees(mirror, doc);
        continue;
      }
      made++;
      steps.push(next);
      agrees(mirror, next);
      const saved = serialise(next);
      expect(serialise(parseDesign(saved))).toBe(saved);
    }
    expect(made).toBeGreaterThan(80);
  });
});

