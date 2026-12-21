import { isLocked } from "./describe";
import { layerChildren } from "./layers";
import { bodyOf, contains, el, parentOf, type Doc } from "./source";

/** Keeps only layers that still exist, and drops a layer whose parent is selected too. */
export function tidy(doc: Doc, ids: number[]): number[] {
  const alive = [...new Set(ids)].filter((id) => el(doc, id));
  return alive.filter((id) => !alive.some((other) => other !== id && contains(doc, other, id)));
}

/** Shift-click: adds a layer to the selection, or takes it out. */
export function toggle(doc: Doc, ids: number[], id: number): number[] {
  return tidy(doc, ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id]);
}

/** Esc: the layer around the selection; nothing once the page itself is reached. */
export function parentSelection(doc: Doc, ids: number[]): number[] {
  const first = ids[0];
  if (first == null) return [];
  const parent = parentOf(doc, first);
  return !parent || parent === bodyOf(doc) || parent.tag === "html" ? [] : [parent.id];
}

/** Enter: the first layer inside the selected one. */
export function childSelection(doc: Doc, ids: number[]): number[] {
  const n = ids.length === 1 ? el(doc, ids[0]!) : undefined;
  const child = n && layerChildren(n).find((c) => !isLocked(doc, c.id));
  return child ? [child.id] : ids;
}

/** Tab and Shift+Tab: the next or previous layer beside the selected one, wrapping around. */
export function siblingSelection(doc: Doc, ids: number[], step: 1 | -1): number[] {
  const first = ids[0];
  const parent = first == null ? bodyOf(doc) : parentOf(doc, first);
  if (!parent) return ids;
  const list = layerChildren(parent);
  if (!list.length) return ids;
  const at = first == null ? (step > 0 ? -1 : 0) : list.findIndex((c) => c.id === first);
  return [list[(at + step + list.length) % list.length]!.id];
}

/** Layers that can be moved together: all in one parent. */
export function sameParent(doc: Doc, ids: number[]): number | null {
  const parents = new Set(ids.map((id) => parentOf(doc, id)?.id));
  const only = parents.size === 1 ? [...parents][0] : undefined;
  return only ?? null;
}
