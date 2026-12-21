import type { Box } from "../model/geometry";
import type { BoxInfo } from "../model/layout";
import { find, type Doc, type ElNode, type Node as ModelNode } from "../model/source";

const SVG = "http://www.w3.org/2000/svg";
const MATH = "http://www.w3.org/1998/Math/MathML";

const shown = (list: ModelNode[]) => list.filter((n) => !(n.kind === "raw" && n.dom === "none"));

/** Set on page elements while a design assembles; never part of the model, so a sync leaves it alone. */
export const ASSEMBLY_ATTR = "data-tl-asm";

/** Keeps the page in the frame equal to the model, and answers what the page knows: boxes, computed styles, what is under a point. */
export class Mirror {
  private nodes = new Map<number, Node>();
  private ids = new WeakMap<Node, number>();
  private synced = new Map<number, ModelNode>();
  private dirty = new Set<number>();
  private top: ModelNode[] = [];
  private syncs = 0;

  constructor(readonly page: Document) {}

  /** Pairs the page the browser parsed with the model, node for node. False when they disagree, so nothing is edited on a wrong pairing. */
  attach(doc: Doc): boolean {
    this.nodes.clear();
    this.synced.clear();
    const pair = (live: Node, model: ModelNode): boolean => {
      if (model.kind === "text") return live.nodeType === 3 && this.keep(live, model);
      if (model.kind === "raw") return live.nodeType === (model.dom === "comment" ? 8 : 10) && this.keep(live, model);
      if (live.nodeType !== 1 || (live as Element).localName.toLowerCase() !== model.tag.toLowerCase()) return false;
      this.keep(live, model);
      if (model.opaque != null) return true;
      return all(live.childNodes, model.children);
    };
    const all = (live: NodeListOf<ChildNode>, list: ModelNode[]): boolean => {
      const want = shown(list);
      if (live.length !== want.length) return false;
      return want.every((m, i) => pair(live[i]!, m));
    };
    const ok = all(this.page.childNodes, doc.children);
    if (ok) this.top = doc.children;
    return ok;
  }

  private keep(live: Node, model: ModelNode): true {
    this.nodes.set(model.id, live);
    this.ids.set(live, model.id);
    this.synced.set(model.id, model);
    return true;
  }

  private make(model: ModelNode, parent: Element): Node {
    if (model.kind === "text") return this.page.createTextNode(model.value);
    if (model.kind === "raw") return this.page.createComment(model.value);
    const ns = model.tag === "svg" ? SVG : model.tag === "math" ? MATH : parent.namespaceURI;
    const made = ns && ns !== "http://www.w3.org/1999/xhtml" ? this.page.createElementNS(ns, model.tag) : this.page.createElement(model.tag);
    if (model.opaque != null) made.innerHTML = model.opaque;
    return made;
  }

  private attrs(live: Element, model: ElNode) {
    const want = new Map(model.attrs.map((a) => [a.name, a.value]));
    for (const a of Array.from(live.attributes)) if (!want.has(a.name) && !a.name.startsWith(ASSEMBLY_ATTR)) live.removeAttribute(a.name);
    for (const [name, value] of want) {
      if (live.getAttribute(name) === value) continue;
      try {
        live.setAttribute(name, value);
      } catch {
        // A name the parser accepted but the DOM refuses stays out of the page; the source still has it.
      }
    }
  }

  /** Puts this level in order first and goes deeper afterwards, so a node moving into a new sibling can't pull the cursor out from under the loop. */
  private children(live: Node, list: ModelNode[]) {
    let cursor: Node | null = live.firstChild;
    const placed: [Node, ModelNode][] = [];
    for (const m of shown(list)) {
      if (m.kind === "raw" && m.dom === "doctype") {
        if (cursor?.nodeType === 10) cursor = cursor.nextSibling;
        continue;
      }
      let node = this.nodes.get(m.id);
      if (!node) {
        if (live.nodeType !== 1) continue;
        node = this.make(m, live as Element);
        this.nodes.set(m.id, node);
        this.ids.set(node, m.id);
      }
      if (node === cursor) cursor = cursor.nextSibling;
      else {
        // The parent it leaves no longer matches what was last synced into it, even if that parent is out of the page for now.
        const from = node.parentNode;
        const left = from && from !== live ? this.ids.get(from) : undefined;
        if (left != null) this.synced.delete(left);
        live.insertBefore(node, cursor);
      }
      placed.push([node, m]);
    }
    while (cursor && live.nodeType === 1) {
      const next: Node | null = cursor.nextSibling;
      live.removeChild(cursor);
      cursor = next;
    }
    for (const [node, m] of placed) this.node(node, m);
  }

  private node(live: Node, model: ModelNode) {
    if (this.synced.get(model.id) === model && !this.dirty.has(model.id)) return;
    if (model.kind === "text") {
      if ((live as Text).data !== model.value) (live as Text).data = model.value;
    } else if (model.kind === "el") {
      this.attrs(live as Element, model);
      if (model.opaque == null) this.children(live, model.children);
      else {
        const before = this.synced.get(model.id);
        if (before?.kind === "el" && before.opaque !== model.opaque) (live as Element).innerHTML = model.opaque;
      }
    }
    this.synced.set(model.id, model);
  }

  /** Changes the page to match the model. Only what differs from the last sync is touched. */
  sync(doc: Doc) {
    if (doc.children !== this.top || this.dirty.size) {
      this.children(this.page, doc.children);
      this.top = doc.children;
    }
    this.dirty.clear();
    if (++this.syncs % 50 === 0) this.prune(doc);
  }

  private prune(doc: Doc) {
    for (const id of this.nodes.keys()) {
      if (find(doc, id)) continue;
      this.nodes.delete(id);
      this.synced.delete(id);
    }
  }

  /** Says a live preview changed this element by hand, so the next sync writes its attributes again. */
  touch(id: number) {
    this.dirty.add(id);
    for (let n = this.nodes.get(id)?.parentNode; n; n = n.parentNode) {
      const up = this.ids.get(n);
      if (up != null) this.dirty.add(up);
    }
  }

  /** Lets go of the page nodes inside an element after a preview replaced them, so the next sync builds them again. */
  forget(model: ElNode) {
    const drop = (list: ModelNode[]) => {
      for (const c of list) {
        this.nodes.delete(c.id);
        this.synced.delete(c.id);
        if (c.kind === "el") drop(c.children);
      }
    };
    drop(model.children);
    this.touch(model.id);
  }

  el(id: number): HTMLElement | null {
    const n = this.nodes.get(id);
    return n?.nodeType === 1 && n.isConnected ? (n as HTMLElement) : null;
  }

  textNode(id: number): Text | null {
    const n = this.nodes.get(id);
    return n?.nodeType === 3 ? (n as Text) : null;
  }

  /** The model element a page node belongs to: itself, or the nearest one above it. */
  idOf(node: Node | null): number | null {
    for (let n = node; n; n = n.parentNode) {
      const id = this.ids.get(n);
      if (id != null && n.nodeType === 1) return id;
    }
    return null;
  }

  textIdAt(x: number, y: number): number | null {
    const page = this.page as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node } | null };
    const node = page.caretPositionFromPoint?.(x, y)?.offsetNode ?? page.caretRangeFromPoint?.(x, y)?.startContainer ?? null;
    return node?.nodeType === 3 ? (this.ids.get(node) ?? null) : null;
  }

  /** Every element under a point, topmost first. */
  hits(x: number, y: number): number[] {
    const out: number[] = [];
    for (const e of this.page.elementsFromPoint(x, y)) {
      const id = this.idOf(e);
      if (id != null && !out.includes(id)) out.push(id);
    }
    return out;
  }

  box(id: number): Box | null {
    const e = this.el(id);
    if (!e) return null;
    const r = e.getBoundingClientRect();
    if (r.width === 0 && r.height === 0 && e.getClientRects().length === 0) return null;
    return { left: r.left, top: r.top, width: r.width, height: r.height };
  }

  textBox(id: number): Box | null {
    const t = this.textNode(id);
    if (!t?.isConnected) return null;
    const range = this.page.createRange();
    range.selectNodeContents(t);
    const r = range.getBoundingClientRect();
    return { left: r.left, top: r.top, width: r.width, height: r.height };
  }

  style(id: number): CSSStyleDeclaration | null {
    const e = this.el(id);
    return e ? (this.page.defaultView ?? window).getComputedStyle(e) : null;
  }

  info(id: number): BoxInfo | null {
    const e = this.el(id);
    const cs = this.style(id);
    if (!e || !cs) return null;
    const parent = e.parentElement;
    const ps = parent ? (this.page.defaultView ?? window).getComputedStyle(parent) : null;
    const n = (v: string) => parseFloat(v) || 0;
    const room = parent ? parent.clientWidth - n(ps!.paddingLeft) - n(ps!.paddingRight) : 0;
    const outer = e.getBoundingClientRect().width + n(cs.marginLeft) + n(cs.marginRight);
    return {
      position: cs.position,
      display: cs.display,
      boxSizing: cs.boxSizing,
      padX: n(cs.paddingLeft) + n(cs.paddingRight),
      padY: n(cs.paddingTop) + n(cs.paddingBottom),
      borderX: n(cs.borderLeftWidth) + n(cs.borderRightWidth),
      borderY: n(cs.borderTopWidth) + n(cs.borderBottomWidth),
      parentDisplay: ps?.display ?? "block",
      parentDirection: ps?.flexDirection ?? "row",
      flexGrow: n(cs.flexGrow),
      flexBasis: cs.flexBasis,
      fills: room > 0 && Math.abs(outer - room) < 1.5,
      left: cs.left === "auto" ? e.offsetLeft : n(cs.left),
      top: cs.top === "auto" ? e.offsetTop : n(cs.top),
    };
  }

  /** A rule in the design's own CSS sets this property with `!important`, so an inline value needs it too. */
  needsImportant(id: number, prop: string): boolean {
    const e = this.el(id);
    if (!e) return false;
    const family = (p: string) => p === prop || prop.startsWith(`${p}-`);
    const check = (rules: CSSRuleList): boolean => {
      for (const rule of Array.from(rules)) {
        const group = rule as CSSGroupingRule;
        if ("cssRules" in rule && !("selectorText" in rule) && check(group.cssRules)) return true;
        const style = rule as CSSStyleRule;
        if (!style.selectorText || !style.style) continue;
        let applies = false;
        try {
          applies = e.matches(style.selectorText);
        } catch {
          applies = false;
        }
        if (!applies) continue;
        for (const p of Array.from(style.style)) if (family(p) || p.startsWith(`${prop}-`)) if (style.style.getPropertyPriority(p) === "important") return true;
      }
      return false;
    };
    for (const sheet of Array.from(this.page.styleSheets)) {
      try {
        if (check(sheet.cssRules)) return true;
      } catch {
        // A stylesheet from another origin can't be read; its rules are left out.
      }
    }
    return false;
  }

  /** The text of every stylesheet the design carries, to read its own variables. */
  css(): string {
    return Array.from(this.page.querySelectorAll("style")).map((s) => s.textContent ?? "").join("\n");
  }

  /** Whether the page resolves a CSS variable at this element. */
  defines(id: number, name: string): boolean {
    return (this.style(id)?.getPropertyValue(name).trim() ?? "") !== "";
  }
}
