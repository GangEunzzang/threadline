import type { NotionSharedItem } from "@threadline/api-client";

export type SharedNode = { item: NotionSharedItem; children: SharedNode[] };

/** What is shared as Notion nests it; something whose parent isn't listed sits at the top. */
export function sharedTree(items: NotionSharedItem[]): SharedNode[] {
  const nodes = new Map(items.map((item) => [item.id, { item, children: [] as SharedNode[] }]));
  const tops: SharedNode[] = [];
  for (const node of nodes.values()) {
    const up = node.item.parent ? nodes.get(node.item.parent) : undefined;
    if (up && up !== node) up.children.push(node);
    else tops.push(node);
  }
  return tops;
}

export function below(node: SharedNode): SharedNode[] {
  return node.children.flatMap((c) => [c, ...below(c)]);
}

/** Ticks or unticks a page with everything under it. */
export function toggled(ticked: ReadonlySet<string>, node: SharedNode): Set<string> {
  const next = new Set(ticked);
  const all = [node, ...below(node)];
  const on = !ticked.has(node.item.id);
  for (const n of all) {
    if (on) next.add(n.item.id);
    else next.delete(n.item.id);
  }
  return next;
}

/** Pages that would be read: ticked pages, and the rows of ticked databases. */
export function pagesIn(items: NotionSharedItem[], ticked: ReadonlySet<string>): number {
  return items.filter((i) => ticked.has(i.id)).reduce((n, i) => n + (i.kind === "page" ? 1 : i.rows), 0);
}

/** Some but not all of what is under a page is ticked. */
export function partly(ticked: ReadonlySet<string>, node: SharedNode): boolean {
  const under = below(node);
  const on = under.filter((n) => ticked.has(n.item.id)).length;
  return ticked.has(node.item.id) ? on < under.length : on > 0;
}
