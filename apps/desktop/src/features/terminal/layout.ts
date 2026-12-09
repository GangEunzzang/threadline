import type { PaneKind, PaneNode, SplitDir, TermLayout, TermPane, TermTab } from "@threadline/api-client";

export type Path = ("a" | "b")[];

let counter = 0;
export function newId(prefix: string): string {
  counter += 1;
  return `${prefix}-${Date.now().toString(36)}${counter.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export function newPane(kind: PaneKind): TermPane {
  return { id: newId("p"), kind };
}

export function agentPane(agent: string): TermPane {
  return newPane({ kind: "agent", agent, session: agent === "codex" ? undefined : crypto.randomUUID(), started: false });
}

export function panesOf(node: PaneNode): TermPane[] {
  return node.type === "pane" ? [node.pane] : [...panesOf(node.a), ...panesOf(node.b)];
}

export function allPanes(layout: TermLayout): TermPane[] {
  return layout.tabs.flatMap((t) => panesOf(t.root));
}

export function activeTab(layout: TermLayout): TermTab | undefined {
  return layout.tabs.find((t) => t.id === layout.active) ?? layout.tabs[0];
}

export function addTab(layout: TermLayout, pane: TermPane): TermLayout {
  const tab: TermTab = { id: newId("t"), root: { type: "pane", pane }, focus: pane.id };
  return { tabs: [...layout.tabs, tab], active: tab.id };
}

function mapTab(layout: TermLayout, tabId: string, fn: (t: TermTab) => TermTab): TermLayout {
  return { ...layout, tabs: layout.tabs.map((t) => (t.id === tabId ? fn(t) : t)) };
}

function splitNode(node: PaneNode, target: string, dir: SplitDir, pane: TermPane): PaneNode {
  if (node.type === "pane") {
    return node.pane.id === target ? { type: "split", dir, ratio: 0.5, a: node, b: { type: "pane", pane } } : node;
  }
  return { ...node, a: splitNode(node.a, target, dir, pane), b: splitNode(node.b, target, dir, pane) };
}

/** Puts `pane` next to `target`, to its right or below it, and focuses it. */
export function split(layout: TermLayout, tabId: string, target: string, dir: SplitDir, pane: TermPane): TermLayout {
  return { ...mapTab(layout, tabId, (t) => ({ ...t, root: splitNode(t.root, target, dir, pane), focus: pane.id })), active: tabId };
}

function removeNode(node: PaneNode, target: string): PaneNode | null {
  if (node.type === "pane") return node.pane.id === target ? null : node;
  const a = removeNode(node.a, target);
  const b = removeNode(node.b, target);
  if (!a) return b;
  if (!b) return a;
  return { ...node, a, b };
}

/** Closes a pane; a tab left without panes closes too. */
export function closePane(layout: TermLayout, target: string): TermLayout {
  const tabs: TermTab[] = [];
  for (const tab of layout.tabs) {
    const root = removeNode(tab.root, target);
    if (!root) continue;
    const left = panesOf(root);
    const first = left[0];
    if (!first) continue;
    tabs.push({ ...tab, root, focus: left.some((p) => p.id === tab.focus) ? tab.focus : first.id });
  }
  const index = layout.tabs.findIndex((t) => t.id === layout.active);
  const active = tabs.some((t) => t.id === layout.active) ? layout.active : tabs[Math.min(Math.max(index, 0), tabs.length - 1)]?.id;
  return { tabs, active };
}

export function closeTab(layout: TermLayout, tabId: string): TermLayout {
  const tab = layout.tabs.find((t) => t.id === tabId);
  return tab ? panesOf(tab.root).reduce((l, p) => closePane(l, p.id), layout) : layout;
}

function setRatioAt(node: PaneNode, path: Path, ratio: number): PaneNode {
  if (node.type === "pane") return node;
  if (path.length === 0) return { ...node, ratio: Math.min(0.85, Math.max(0.15, ratio)) };
  const [head, ...rest] = path;
  return head === "a" ? { ...node, a: setRatioAt(node.a, rest, ratio) } : { ...node, b: setRatioAt(node.b, rest, ratio) };
}

export function setRatio(layout: TermLayout, tabId: string, path: Path, ratio: number): TermLayout {
  return mapTab(layout, tabId, (t) => ({ ...t, root: setRatioAt(t.root, path, ratio) }));
}

export function focusPane(layout: TermLayout, tabId: string, pane: string): TermLayout {
  return { ...mapTab(layout, tabId, (t) => ({ ...t, focus: pane })), active: tabId };
}

export function selectTab(layout: TermLayout, tabId: string): TermLayout {
  return { ...layout, active: tabId };
}

/** Whether the chat's own session already has a pane, so it isn't opened twice. */
export function hasSession(layout: TermLayout, session: string): boolean {
  return allPanes(layout).some((p) => p.kind.kind === "agent" && p.kind.session === session);
}

export function agentLabel(agent: string): string {
  return agent === "codex" ? "Codex" : agent === "claude_code" || agent === "claude" ? "Claude Code" : agent;
}

export type Box = { x: number; y: number; w: number; h: number };
export type Placed = { pane: TermPane; box: Box };
export type Divider = { path: Path; dir: SplitDir; area: Box; at: number };

/** Where each pane and divider of a tab sits, as fractions of the tab's area. */
export function place(node: PaneNode, box: Box = { x: 0, y: 0, w: 1, h: 1 }, path: Path = []): { panes: Placed[]; dividers: Divider[] } {
  if (node.type === "pane") return { panes: [{ pane: node.pane, box }], dividers: [] };
  const right = node.dir === "right";
  const a: Box = right ? { ...box, w: box.w * node.ratio } : { ...box, h: box.h * node.ratio };
  const b: Box = right ? { ...box, x: box.x + a.w, w: box.w - a.w } : { ...box, y: box.y + a.h, h: box.h - a.h };
  const first = place(node.a, a, [...path, "a"]);
  const second = place(node.b, b, [...path, "b"]);
  const divider: Divider = { path, dir: node.dir, area: box, at: right ? b.x : b.y };
  return { panes: [...first.panes, ...second.panes], dividers: [divider, ...first.dividers, ...second.dividers] };
}
