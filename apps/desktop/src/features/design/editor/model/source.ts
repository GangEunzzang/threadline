import { parse, parseFragment, serialize } from "parse5";

/** `pre` is the source between the previous attribute (or the tag name) and this one; `raw` is the attribute as written. */
export type Attr = { name: string; value: string; pre: string; raw: string };
export type TextNode = { kind: "text"; id: number; raw: string; value: string };
/** Source the editor never changes. `dom` says what it is in the page: nothing for whitespace the parser drops and stray tags. */
export type RawNode = { kind: "raw"; id: number; raw: string; dom: "comment" | "doctype" | "none"; value: string };
export type ElNode = {
  kind: "el";
  id: number;
  tag: string;
  /** `<div` as written, or empty for an element the parser implied (html, head, body, tbody). */
  lead: string;
  attrs: Attr[];
  trail: string;
  close: string;
  children: Node[];
  /** The inner source of an element edited as one piece: svg, select, style, script and the like. */
  opaque: string | null;
};
export type Node = ElNode | TextNode | RawNode;
export type Doc = {
  children: Node[];
  /** `</body></html>` and what follows, kept apart so the body can be parsed and written without it. */
  tail: string;
  /** The source had markup that can't be written back as it was, so it was rewritten once in standard form. */
  normalised: boolean;
};

const OPAQUE = new Set(["script", "style", "textarea", "title", "template", "svg", "math", "select", "noscript", "iframe", "object", "canvas", "video", "audio", "picture", "noframes", "xmp", "plaintext"]);
const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);

export const isVoid = (tag: string) => VOID.has(tag);

type Loc = { startOffset: number; endOffset: number };
type ElLoc = Loc & { startTag?: Loc; endTag?: Loc; attrs?: Record<string, Loc> };
type P5 = {
  nodeName: string;
  tagName?: string;
  value?: string;
  data?: string;
  attrs?: { name: string; value: string; prefix?: string }[];
  childNodes?: P5[];
  sourceCodeLocation?: (Loc & ElLoc) | null;
};

class NotStable extends Error {}

/** Ids are unique for the whole session, so a node made after an undo never shares one with a node that was undone. */
let lastId = 0;
const newId = () => ++lastId;

const TAIL = /(?:<\/body\s*>\s*(?:<\/html\s*>)?\s*|<\/html\s*>\s*)$/i;

function splitTail(html: string): [string, string] {
  const m = TAIL.exec(html);
  return m ? [html.slice(0, m.index), m[0]] : [html, ""];
}

const ranges = new WeakMap<P5, Loc | null>();

/** Where a node sits in the source. An element left open at the end of the file reaches as far as what it holds. */
function rangeOf(n: P5): Loc | null {
  if (ranges.has(n)) return ranges.get(n)!;
  const loc = n.sourceCodeLocation as ElLoc | null | undefined;
  let start = loc ? loc.startOffset : Infinity;
  let end = loc ? loc.endOffset : -1;
  if (!loc || (n.tagName && !loc.endTag)) {
    for (const c of n.childNodes ?? []) {
      const r = rangeOf(c);
      if (!r) continue;
      start = Math.min(start, r.startOffset);
      end = Math.max(end, r.endOffset);
    }
  }
  const out = end < 0 ? null : { startOffset: start, endOffset: end };
  ranges.set(n, out);
  return out;
}

function build(source: string): { children: Node[] } {
  const gap = (from: number, to: number): RawNode => ({ kind: "raw", id: newId(), raw: source.slice(from, to), dom: "none", value: "" });

  const kids = (list: P5[], from: number, to: number): Node[] => {
    const out: Node[] = [];
    let at = from;
    for (const c of list) {
      const r = rangeOf(c);
      if (r) {
        if (r.startOffset < at || r.endOffset > to) throw new NotStable();
        if (r.startOffset > at) out.push(gap(at, r.startOffset));
        at = r.endOffset;
      }
      out.push(node(c, r));
    }
    if (at < to) out.push(gap(at, to));
    return out;
  };

  const node = (n: P5, r: Loc | null): Node => {
    if (n.nodeName === "#text") {
      if (!r) throw new NotStable();
      return { kind: "text", id: newId(), raw: source.slice(r.startOffset, r.endOffset), value: n.value ?? "" };
    }
    if (n.nodeName === "#comment" || n.nodeName === "#documentType") {
      if (!r) throw new NotStable();
      return { kind: "raw", id: newId(), raw: source.slice(r.startOffset, r.endOffset), dom: n.nodeName === "#comment" ? "comment" : "doctype", value: n.data ?? "" };
    }
    const tag = n.tagName ?? n.nodeName;
    const loc = n.sourceCodeLocation as ElLoc | null | undefined;
    const own = newId();
    if (!loc?.startTag) {
      if (loc) throw new NotStable();
      return { kind: "el", id: own, tag, lead: "", attrs: (n.attrs ?? []).map((a) => attr(a.name, a.value)), trail: "", close: "", children: r ? kids(n.childNodes ?? [], r.startOffset, r.endOffset) : (n.childNodes ?? []).map((c) => node(c, null)), opaque: null };
    }
    const s = loc.startTag;
    const lead = source.slice(s.startOffset, s.startOffset + 1 + tag.length);
    if (lead.slice(1).toLowerCase() !== tag.toLowerCase()) throw new NotStable();
    const places = (n.attrs ?? [])
      .map((a) => ({ a, at: loc.attrs?.[a.name] ?? loc.attrs?.[a.name.toLowerCase()] ?? loc.attrs?.[`${a.prefix}:${a.name}`.toLowerCase()] }))
      .filter((x): x is { a: { name: string; value: string; prefix?: string }; at: Loc } => !!x.at)
      .sort((x, y) => x.at.startOffset - y.at.startOffset);
    if (places.length !== (n.attrs ?? []).length) throw new NotStable();
    let at = s.startOffset + lead.length;
    const attrs: Attr[] = places.map(({ a, at: p }) => {
      const made = { name: a.prefix ? `${a.prefix}:${a.name}` : a.name, value: a.value, pre: source.slice(at, p.startOffset), raw: source.slice(p.startOffset, p.endOffset) };
      at = p.endOffset;
      return made;
    });
    const trail = source.slice(at, s.endOffset);
    const inner = loc.endTag ? loc.endTag.startOffset : r!.endOffset;
    const close = loc.endTag ? source.slice(loc.endTag.startOffset, loc.endTag.endOffset) : "";
    if (OPAQUE.has(tag)) return { kind: "el", id: own, tag, lead, attrs, trail, close, children: [], opaque: source.slice(s.endOffset, inner) };
    return { kind: "el", id: own, tag, lead, attrs, trail, close, children: kids(n.childNodes ?? [], s.endOffset, inner), opaque: null };
  };

  const document = parse(source, { sourceCodeLocationInfo: true, scriptingEnabled: false }) as unknown as P5;
  return { children: kids(document.childNodes ?? [], 0, source.length) };
}

function emit(n: Node, out: string[]) {
  if (n.kind !== "el") {
    out.push(n.raw);
    return;
  }
  out.push(n.lead);
  for (const a of n.attrs) if (n.lead) out.push(a.pre, a.raw);
  out.push(n.trail);
  if (n.opaque != null) out.push(n.opaque);
  else for (const c of n.children) emit(c, out);
  out.push(n.close);
}

export function serialiseNode(n: Node): string {
  const out: string[] = [];
  emit(n, out);
  return out.join("");
}

const body = (doc: Doc) => doc.children.map(serialiseNode).join("");

/** The design's HTML with every edit written into it; text nobody touched comes out exactly as it went in. */
export function serialise(doc: Doc): string {
  return body(doc) + doc.tail;
}

/** Reads a design into a tree that remembers how every part was written. */
export function parseDesign(html: string): Doc {
  const [prefix, tail] = splitTail(html);
  try {
    const built = build(prefix);
    const doc: Doc = { ...built, tail, normalised: false };
    if (body(doc) === prefix) return doc;
  } catch (e) {
    if (!(e instanceof NotStable)) throw e;
  }
  const standard = serialize(parse(html, { scriptingEnabled: false }));
  const [p2, t2] = splitTail(standard);
  try {
    const doc: Doc = { ...build(p2), tail: t2, normalised: true };
    if (body(doc) === p2) return doc;
  } catch (e) {
    if (!(e instanceof NotStable)) throw e;
  }
  throw new Error("This design's HTML can't be edited by hand.");
}

const escapeText = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\u00a0/g, "&nbsp;");
const escapeAttr = (s: string) => s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/\u00a0/g, "&nbsp;");

function attr(name: string, value: string, written = name): Attr {
  return { name, value, pre: " ", raw: value === "" ? written : `${written}="${escapeAttr(value)}"` };
}

export type Place = { node: Node; parent: ElNode | null; index: number };
type Index = Map<number, Place>;
const indexes = new WeakMap<Doc, Index>();

function indexOf(doc: Doc): Index {
  let index = indexes.get(doc);
  if (index) return index;
  index = new Map();
  const walk = (list: Node[], parent: ElNode | null) => {
    list.forEach((node, i) => {
      index!.set(node.id, { node, parent, index: i });
      if (node.kind === "el") walk(node.children, node);
    });
  };
  walk(doc.children, null);
  indexes.set(doc, index);
  return index;
}

export function place(doc: Doc, id: number): Place | undefined {
  return indexOf(doc).get(id);
}

export function find(doc: Doc, id: number): Node | undefined {
  return indexOf(doc).get(id)?.node;
}

export function el(doc: Doc, id: number): ElNode | undefined {
  const n = find(doc, id);
  return n?.kind === "el" ? n : undefined;
}

export function parentOf(doc: Doc, id: number): ElNode | null {
  return indexOf(doc).get(id)?.parent ?? null;
}

/** Nearest first, up to and including the body. */
export function ancestors(doc: Doc, id: number): ElNode[] {
  const out: ElNode[] = [];
  for (let p = parentOf(doc, id); p && p.tag !== "html"; p = parentOf(doc, p.id)) out.push(p);
  return out;
}

export function contains(doc: Doc, ancestor: number, id: number): boolean {
  for (let p = parentOf(doc, id); p; p = parentOf(doc, p.id)) if (p.id === ancestor) return true;
  return false;
}

export function bodyOf(doc: Doc): ElNode | undefined {
  const html = doc.children.find((n): n is ElNode => n.kind === "el" && n.tag === "html");
  return html?.children.find((n): n is ElNode => n.kind === "el" && n.tag === "body");
}

export const elements = (n: ElNode): ElNode[] => n.children.filter((c): c is ElNode => c.kind === "el");

export function attrOf(n: ElNode, name: string): string | undefined {
  return n.attrs.find((a) => a.name === name)?.value;
}

const blank = (n: Node | undefined): n is TextNode => n?.kind === "text" && /^\s*$/.test(n.value);

/** Rebuilds the path from one node to the root, sharing every untouched branch. */
function replace(doc: Doc, id: number, change: (n: Node) => Node[]): Doc {
  const at = indexOf(doc).get(id);
  if (!at) return doc;
  const swap = (list: Node[], i: number, next: Node[]) => [...list.slice(0, i), ...next, ...list.slice(i + 1)];
  let next = change(at.node);
  if (next.length === 1 && next[0] === at.node) return doc;
  let index = at.index;
  let parent = at.parent;
  while (parent) {
    const up = indexOf(doc).get(parent.id)!;
    next = [{ ...parent, children: swap(parent.children, index, next) }];
    index = up.index;
    parent = up.parent;
  }
  return { ...doc, children: swap(doc.children, index, next) };
}

function update(doc: Doc, id: number, change: (n: ElNode) => ElNode): Doc {
  return replace(doc, id, (n) => (n.kind === "el" ? [change(n)] : [n]));
}

/** An implied element gets its start tag written the first time it needs an attribute. */
function written(n: ElNode): ElNode {
  return n.lead ? n : { ...n, lead: `<${n.tag}`, trail: ">" };
}

/** Sets an attribute, or removes it with `null`. Other attributes keep their source text. */
export function setAttr(doc: Doc, id: number, name: string, value: string | null): Doc {
  return update(doc, id, (n) => {
    const i = n.attrs.findIndex((a) => a.name === name);
    if (value == null) return i < 0 ? n : { ...n, attrs: n.attrs.filter((_, k) => k !== i) };
    if (i >= 0) {
      if (n.attrs[i]!.value === value) return n;
      const made = attr(name, value, /^[^\s=]+/.exec(n.attrs[i]!.raw)?.[0]);
      return { ...n, attrs: n.attrs.map((a, k) => (k === i ? { ...made, pre: a.pre } : a)) };
    }
    const base = written(n);
    return { ...base, attrs: [...base.attrs, attr(name, value)] };
  });
}

export function setText(doc: Doc, id: number, value: string): Doc {
  return replace(doc, id, (n) => (n.kind === "text" && n.value !== value ? [{ ...n, value, raw: escapeText(value) }] : [n]));
}

/** The text an element shows when it holds only text and line breaks; `null` when it holds other elements. */
export function plainText(n: ElNode): string | null {
  if (n.opaque != null) return null;
  let out = "";
  for (const c of n.children) {
    if (c.kind === "text") out += c.value;
    else if (c.kind === "el" && c.tag === "br") out += "\n";
    else if (c.kind === "el") return null;
  }
  return out;
}

/** Replaces what an element says, writing line breaks as `<br>`. */
export function setPlainText(doc: Doc, id: number, value: string): Doc {
  const children: Node[] = [];
  value.split("\n").forEach((line, i) => {
    if (i > 0) children.push({ kind: "el", id: newId(), tag: "br", lead: "<br", attrs: [], trail: ">", close: "", children: [], opaque: null });
    if (line) children.push({ kind: "text", id: newId(), value: line, raw: escapeText(line) });
  });
  const only = el(doc, id)?.children;
  if (only?.length === 1 && only[0]!.kind === "text" && children.length === 1 && children[0]!.kind === "text") return setText(doc, only[0]!.id, value);
  return update(doc, id, (n) => ({ ...n, children }));
}

/** Takes a node out, with the indentation in front of it when that would be left dangling. */
export function removeNode(doc: Doc, id: number): Doc {
  const at = indexOf(doc).get(id);
  if (!at?.parent) return doc;
  const list = at.parent.children;
  const before = list[at.index - 1];
  const after = list[at.index + 1];
  const drop = blank(before) && (after === undefined || blank(after)) ? 1 : 0;
  return update(doc, at.parent.id, (p) => ({ ...p, children: [...p.children.slice(0, at.index - drop), ...p.children.slice(at.index + 1)] }));
}

/** A copy of a node and everything in it, with ids of its own. */
export function cloneNode(n: Node): Node {
  if (n.kind !== "el") return { ...n, id: newId() };
  return { ...n, id: newId(), children: n.children.map(cloneNode) };
}

/** Puts nodes into `parent` in front of the element `before`, or at the end, indented like their new neighbours. */
export function insertNodes(doc: Doc, parentId: number, before: number | null, nodes: Node[]): Doc {
  return update(doc, parentId, (p) => {
    const list = p.children;
    const i = before == null ? -1 : list.findIndex((c) => c.id === before);
    const copy = (ws: TextNode): TextNode => ({ ...ws, id: newId() });
    if (i >= 0) {
      const indent = list[i - 1];
      const added = blank(indent) ? nodes.flatMap((n) => [n, copy(indent)]) : nodes;
      return { ...p, children: [...list.slice(0, i), ...added, ...list.slice(i)] };
    }
    let lastEl = list.length - 1;
    while (lastEl >= 0 && list[lastEl]!.kind !== "el") lastEl--;
    const indent = lastEl > 0 ? list[lastEl - 1] : undefined;
    const end = blank(list[list.length - 1]) ? list.length - 1 : list.length;
    const added = blank(indent) && end < list.length ? nodes.flatMap((n) => [copy(indent), n]) : nodes;
    return { ...p, children: [...list.slice(0, end), ...added, ...list.slice(end)] };
  });
}

/** Moves elements among their siblings: the elements trade places and the text between them stays where it was. */
function reorder(doc: Doc, parent: ElNode, ids: number[], before: number | null): Doc {
  const slots = parent.children.map((c, i) => (c.kind === "el" ? i : -1)).filter((i) => i >= 0);
  const order = slots.map((i) => parent.children[i] as ElNode);
  const moving = order.filter((e) => ids.includes(e.id));
  const rest = order.filter((e) => !ids.includes(e.id));
  const at = before == null ? rest.length : rest.findIndex((e) => e.id === before);
  if (at < 0) return doc;
  const next = [...rest.slice(0, at), ...moving, ...rest.slice(at)];
  if (next.every((e, i) => e === order[i])) return doc;
  const children = [...parent.children];
  slots.forEach((slot, i) => (children[slot] = next[i]!));
  return update(doc, parent.id, (p) => ({ ...p, children }));
}

/** Moves elements to `parent`, in front of `before` or at the end. A move into a node's own subtree is ignored. */
export function moveNodes(doc: Doc, ids: number[], parentId: number, before: number | null): Doc {
  const target = el(doc, parentId);
  if (!target || target.opaque != null || isVoid(target.tag)) return doc;
  if (before != null && ids.includes(before)) return doc;
  if (ids.some((id) => id === parentId || contains(doc, id, parentId))) return doc;
  const nodes = ids.map((id) => el(doc, id)).filter((n): n is ElNode => !!n);
  if (!nodes.length) return doc;
  if (nodes.every((n) => parentOf(doc, n.id)?.id === parentId)) return reorder(doc, target, ids, before);
  let out = doc;
  for (const n of nodes) out = removeNode(out, n.id);
  return insertNodes(out, parentId, before, nodes);
}

/** A copy right after each element. Returns the ids of the copies. */
export function duplicateNodes(doc: Doc, ids: number[]): { doc: Doc; ids: number[] } {
  let out = doc;
  const made: number[] = [];
  for (const id of ids) {
    const at = place(out, id);
    if (!at?.parent || at.node.kind !== "el") continue;
    const copied = cloneNode(at.node);
    const nextEl = at.parent.children.slice(at.index + 1).find((c) => c.kind === "el");
    out = insertNodes(out, at.parent.id, nextEl?.id ?? null, [copied]);
    made.push(copied.id);
  }
  return { doc: out, ids: made };
}

/** Wraps sibling elements in a new element where the first of them was. */
export function wrapNodes(doc: Doc, ids: number[], tag = "div"): { doc: Doc; id: number | null } {
  const first = ids.map((id) => place(doc, id)).filter((p): p is Place => !!p?.parent && p.node.kind === "el").sort((a, b) => a.index - b.index)[0];
  if (!first?.parent) return { doc, id: null };
  const parent = first.parent;
  const picked = parent.children.filter((c): c is ElNode => c.kind === "el" && ids.includes(c.id));
  if (picked.length !== ids.length) return { doc, id: null };
  const from = parent.children.indexOf(picked[0]!);
  const to = parent.children.indexOf(picked[picked.length - 1]!);
  const span = parent.children.slice(from, to + 1);
  const inside = span.every((c) => c.kind !== "el" || ids.includes(c.id)) ? span : picked;
  const id = newId();
  const wrapper: ElNode = { kind: "el", id, tag, lead: `<${tag}`, attrs: [], trail: ">", close: `</${tag}>`, children: inside, opaque: null };
  const children = inside === span ? [...parent.children.slice(0, from), wrapper, ...parent.children.slice(to + 1)] : [...parent.children.slice(0, from), wrapper, ...parent.children.slice(from).filter((c) => !picked.includes(c as ElNode))];
  return { doc: update(doc, parent.id, (p) => ({ ...p, children })), id };
}

/** Replaces an element with what it holds. Returns the ids of the elements that came out. */
export function unwrapNode(doc: Doc, id: number): { doc: Doc; ids: number[] } {
  const n = el(doc, id);
  if (!n || n.opaque != null || !parentOf(doc, id) || !elements(n).length) return { doc, ids: [] };
  return { doc: replace(doc, id, () => n.children), ids: elements(n).map((c) => c.id) };
}

function adopt(n: P5): Node | null {
  if (n.nodeName === "#text") return { kind: "text", id: newId(), value: n.value ?? "", raw: escapeText(n.value ?? "") };
  if (n.nodeName === "#comment") return null;
  const tag = n.tagName ?? n.nodeName;
  const id = newId();
  const attrs = (n.attrs ?? []).map((a) => attr(a.name, a.value));
  const base = { kind: "el" as const, id, tag, lead: `<${tag}`, attrs, trail: ">", close: isVoid(tag) ? "" : `</${tag}>` };
  if (OPAQUE.has(tag)) return { ...base, children: [], opaque: serialize(n as never) };
  return { ...base, children: (n.childNodes ?? []).map(adopt).filter((c): c is Node => !!c), opaque: null };
}

/** Elements from a piece of HTML, such as a paste, ready to insert. */
export function nodesFrom(html: string): Node[] {
  const fragment = parseFragment(html, { scriptingEnabled: false }) as unknown as P5;
  return (fragment.childNodes ?? []).map(adopt).filter((c): c is Node => !!c && (c.kind === "el" || !blank(c)));
}

export function count(doc: Doc): number {
  return indexOf(doc).size;
}

function shape(list: Node[], depth: number, out: string[]) {
  for (const n of list) {
    if (n.kind !== "el") continue;
    out.push(`${depth}${n.tag}`);
    shape(n.children, depth + 1, out);
  }
}

/** Whether the saved file would read back as this same tree. HTML closes some elements on its own (a block inside a paragraph, a link inside a link), so a move that reads back differently is not made. */
export function sound(doc: Doc): boolean {
  const mine: string[] = [];
  shape(doc.children, 0, mine);
  let again: Doc;
  try {
    again = parseDesign(serialise(doc));
  } catch {
    return false;
  }
  if (again.normalised && !doc.normalised) return false;
  const theirs: string[] = [];
  shape(again.children, 0, theirs);
  return mine.length === theirs.length && mine.every((t, i) => t === theirs[i]);
}
