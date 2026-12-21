import { baseName, layerName, LOCK_ATTR } from "./describe";
import { attrOf, bodyOf, elements, type Doc, type ElNode } from "./source";
import { parseStyle } from "./style";

const SKIP = new Set(["script", "style", "link", "meta", "template", "noscript", "br", "wbr", "title", "base", "head"]);

export type LayerRow = {
  id: number;
  depth: number;
  name: string;
  kind: string;
  tag: string;
  parent: number | null;
  children: number;
  open: boolean;
  hidden: boolean;
  locked: boolean;
  /** Hidden or locked because a layer above it is. */
  inherited: boolean;
};

export const layerChildren = (n: ElNode): ElNode[] => (n.opaque != null ? [] : elements(n).filter((c) => !SKIP.has(c.tag)));

export function isHidden(n: ElNode): boolean {
  if (attrOf(n, "hidden") != null) return true;
  const display = parseStyle(attrOf(n, "style") ?? "").filter((d) => d.prop === "display").pop();
  return display?.value === "none";
}

/** The rows of the layers list: every layer under the page whose parents are all open. */
export function layerRows(doc: Doc, open: ReadonlySet<number>): LayerRow[] {
  const out: LayerRow[] = [];
  const body = bodyOf(doc);
  if (!body) return out;
  const walk = (n: ElNode, depth: number, parent: number | null, hidden: boolean, locked: boolean) => {
    const kids = layerChildren(n);
    const ownHidden = isHidden(n);
    const ownLocked = attrOf(n, LOCK_ATTR) != null;
    const isOpen = open.has(n.id);
    out.push({ id: n.id, depth, name: layerName(n), kind: baseName(n), tag: n.tag, parent, children: kids.length, open: isOpen, hidden: hidden || ownHidden, locked: locked || ownLocked, inherited: (hidden && !ownHidden) || (locked && !ownLocked) });
    if (isOpen) for (const c of kids) walk(c, depth + 1, n.id, hidden || ownHidden, locked || ownLocked);
  };
  for (const c of layerChildren(body)) walk(c, 0, body.id, false, false);
  return out;
}

/** Every layer from the page down to `id`, to open the list at a selected layer. */
export function pathTo(doc: Doc, id: number): number[] {
  const body = bodyOf(doc);
  const out: number[] = [];
  const walk = (n: ElNode): boolean => {
    if (n.id === id) return true;
    for (const c of layerChildren(n)) {
      if (walk(c)) {
        if (n !== body) out.unshift(n.id);
        return true;
      }
    }
    return false;
  };
  if (body) walk(body);
  return out;
}

/** Layers in the order the list shows them, for moving through them with the keyboard. */
export function layerOrder(doc: Doc): number[] {
  const out: number[] = [];
  const walk = (n: ElNode) => {
    for (const c of layerChildren(n)) {
      out.push(c.id);
      walk(c);
    }
  };
  const body = bodyOf(doc);
  if (body) walk(body);
  return out;
}
