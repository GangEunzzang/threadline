import type { Doc, Node } from "../editor/model/source";

const LOOK = 12;

const sign = (n: Node) => (n.kind === "el" ? `e:${n.tag}` : n.kind === "raw" ? `r:${n.dom}` : "t");

function pair(prev: Node[], next: Node[]) {
  let at = 0;
  for (const n of next) {
    const want = sign(n);
    let hit = -1;
    for (let k = at; k < prev.length && k < at + LOOK; k++) {
      if (sign(prev[k]!) === want) {
        hit = k;
        break;
      }
    }
    if (hit < 0) continue;
    const old = prev[hit]!;
    at = hit + 1;
    n.id = old.id;
    if (n.kind === "el" && old.kind === "el") pair(old.children, n.children);
  }
}

/**
 * Gives the nodes of a freshly parsed design the ids of the nodes they stand for in the version shown before,
 * so the page is patched where it changed instead of built again. `next` must not have been read yet.
 */
export function adoptIds(prev: Doc, next: Doc): Doc {
  pair(prev.children, next.children);
  return next;
}
