import type { DesignEdit, EditView } from "@threadline/api-client";
import { createStore, type StoreApi } from "zustand/vanilla";
import { tr, type Dict } from "../../../shared/i18n";
import { Mirror } from "./dom/mirror";
import { createEdit, deleteEdit, groupEdit, isLocked, LOCK_ATTR, moveEdit, NAME_ATTR, restoreEdit, selectorOf, styleEdit, styleEdits, textEdit, ungroupEdit, visibilityEdit } from "./model/describe";
import { align as alignBoxes, distribute as spread, union, type Align, type Box, type Handle } from "./model/geometry";
import { canRedo, canUndo, current, jump, mergeEdits, push, redo, start, stepEdits, undo, type EditRecord, type History } from "./model/history";
import { alignPatch, isFree, movePatch, resizePatch } from "./model/layout";
import { isHidden, layerChildren, pathTo } from "./model/layers";
import { childSelection, parentSelection, sameParent, siblingSelection, tidy, toggle } from "./model/selection";
import { attrOf, bodyOf, duplicateNodes, el, find, insertNodes, moveNodes, nodesFrom, parentOf, parseDesign, plainText, removeNode, serialise, serialiseNode, setAttr, setPlainText, setText, sound, unwrapNode, wrapNodes, type Doc } from "./model/source";
import { inlineValue, setStyle, type StylePatch } from "./model/style";
import { cssFor, designTokens, parseColor, toHex, type DesignToken } from "./model/tokens";

const text: Dict<"opened" | "renamed" | "locked" | "unlocked" | "aligned" | "distributed" | "sent"> = {
  en: { sent: "Sent to the agent", opened: "Opened", renamed: "Renamed a layer", locked: "Locked a layer", unlocked: "Unlocked a layer", aligned: "Aligned", distributed: "Distributed evenly" },
  ko: { sent: "에이전트에 보냄", opened: "열기", renamed: "레이어 이름 변경", locked: "레이어 잠금", unlocked: "레이어 잠금 해제", aligned: "정렬", distributed: "고르게 분배" },
};

export type TextEditing = { el: number; text: number | null; value: string; before: string };

export type EditorState = {
  doc: Doc;
  history: History;
  selection: number[];
  open: ReadonlySet<number>;
  editing: TextEditing | null;
  /** Bumps when the whole page has to load again: on open and when a version is restored. */
  frame: number;
  ready: boolean;
  broken: boolean;
  /** Bumps whenever the page changed, so panels read boxes and styles again. */
  tick: number;
  /** Bumps when a move was not made because HTML wouldn't keep it. */
  refused: number;
};

/** A computed value the way a person would write it: hex for colours, whole pixels for lengths. */
const pretty = (value: string) => {
  const c = value.startsWith("rgb") ? parseColor(value) : null;
  if (c) return c[3] === 0 ? "transparent" : toHex(c);
  return value.replace(/(-?\d+\.\d+)px/g, (_, n: string) => `${Math.round(parseFloat(n))}px`);
};

/** One editing session of one design option: the model, its history and the page that shows it. */
export class Editor {
  readonly store: StoreApi<EditorState>;
  mirror: Mirror | null = null;
  /** The repository's design tokens; the design's own variables are added once its page is read. */
  system: DesignToken[] = [];
  own: DesignToken[] = [];
  private base: EditRecord[];
  private copied: string | null = null;
  private retried = false;

  constructor(html: string, saved: EditView[] = []) {
    const doc = parseDesign(html);
    this.base = saved.map((e, i) => ({ key: `saved:${i}`, target: -1, summary: e.summary, selector: e.selector, before: e.before, after: e.after, token: e.token ?? undefined }));
    this.store = createStore<EditorState>(() => ({ doc, history: start(doc, tr(text)("opened"), Date.now()), selection: [], open: new Set(), editing: null, frame: 0, ready: false, broken: false, tick: 0, refused: 0 }));
  }

  get state() {
    return this.store.getState();
  }

  setSystem(tokens: DesignToken[]) {
    this.system = tokens;
  }

  get doc() {
    return this.state.doc;
  }

  get tokens(): DesignToken[] {
    return [...this.system, ...this.own.filter((t) => !this.system.some((s) => s.name === t.name))];
  }

  /** The design as it would be saved now. */
  html(): string {
    return serialise(this.doc);
  }

  /** Every hand edit of this revision in words, with selectors that hold in the file as it is now. */
  edits(): DesignEdit[] {
    const doc = this.doc;
    return mergeEdits([...this.base, ...stepEdits(this.state.history)]).map((e) => ({
      summary: e.summary,
      selector: e.target >= 0 && el(doc, e.target) ? selectorOf(doc, e.target) : e.selector,
      before: e.before,
      after: e.after,
      token: e.token ?? null,
    }));
  }

  /** Something differs from what was opened. */
  changed(): boolean {
    return this.state.history.entries.length > 1;
  }

  /** Takes the page the frame loaded. When the browser read the HTML differently than the model did, the page's own reading becomes the model once. */
  attach(page: Document) {
    const mirror = new Mirror(page);
    if (!mirror.attach(this.doc)) {
      if (this.retried) {
        this.store.setState({ broken: true, ready: false });
        return;
      }
      this.retried = true;
      const type = page.doctype ? `<!DOCTYPE ${page.doctype.name}>` : "";
      const doc = parseDesign(type + page.documentElement.outerHTML);
      this.store.setState((s) => ({ doc: { ...doc, normalised: true }, history: start(doc, tr(text)("opened"), Date.now()), selection: [], frame: s.frame + 1, ready: false }));
      return;
    }
    this.mirror = mirror;
    this.own = designTokens(mirror.css());
    this.store.setState((s) => ({ ready: true, tick: s.tick + 1 }));
  }

  detach() {
    this.mirror = null;
    this.store.setState({ ready: false });
  }

  private rootOf(doc: Doc) {
    return doc.children.find((n) => n.kind === "el")?.id;
  }

  private show(doc: Doc, selection: number[]) {
    const open = new Set(this.state.open);
    for (const id of selection) for (const up of pathTo(doc, id)) open.add(up);
    if (this.rootOf(doc) !== this.rootOf(this.doc)) {
      this.mirror = null;
      this.retried = false;
      this.store.setState((s) => ({ doc, selection, open, ready: false, frame: s.frame + 1 }));
      return;
    }
    this.mirror?.sync(doc);
    this.store.setState((s) => ({ doc, selection, open, tick: s.tick + 1 }));
  }

  /** Says the page looks different though the design is the same, as when it is shown under another design set. */
  repaint() {
    this.store.setState((s) => ({ tick: s.tick + 1 }));
  }

  /** Shows another state of this design without making it a step, as when it is played back. */
  present(doc: Doc) {
    this.mirror?.sync(doc);
    this.store.setState((s) => ({ doc, selection: [], editing: null, tick: s.tick + 1 }));
  }

  /** Puts the page back to the model after a live preview wrote on it. */
  private settle(ids: number[]) {
    for (const id of ids) this.mirror?.touch(id);
    this.mirror?.sync(this.doc);
  }

  private commit(label: string, doc: Doc, edits: (EditRecord | null)[], selection?: number[], group?: string, structural = false) {
    if (doc === this.doc) return;
    if (structural && !sound(doc)) {
      this.store.setState((s) => ({ refused: s.refused + 1 }));
      this.mirror?.sync(this.doc);
      return;
    }
    const picked = tidy(doc, selection ?? this.state.selection);
    const history = push(this.state.history, { doc, label, edits: edits.filter((e): e is EditRecord => !!e), selection: picked, at: Date.now(), group });
    this.store.setState({ history });
    this.show(doc, picked);
  }

  private travel(history: History) {
    if (history === this.state.history) return;
    const entry = current(history);
    this.store.setState({ history, editing: null });
    this.show(entry.doc, tidy(entry.doc, entry.selection.length ? entry.selection : this.state.selection));
  }

  undo = () => this.travel(undo(this.state.history));
  redo = () => this.travel(redo(this.state.history));
  jump = (index: number) => this.travel(jump(this.state.history, index));
  canUndo = () => canUndo(this.state.history);
  canRedo = () => canRedo(this.state.history);

  select = (ids: number[]) => {
    const doc = this.doc;
    const next = tidy(doc, ids);
    const open = new Set(this.state.open);
    for (const id of next) for (const up of pathTo(doc, id)) open.add(up);
    this.store.setState({ selection: next, open });
  };
  toggleSelect = (id: number) => this.select(toggle(this.doc, this.state.selection, id));
  selectParent = () => this.select(parentSelection(this.doc, this.state.selection));
  selectChild = () => this.select(childSelection(this.doc, this.state.selection));
  selectSibling = (step: 1 | -1) => this.select(siblingSelection(this.doc, this.state.selection, step));
  selectAll = () => {
    const first = this.state.selection[0];
    const parent = first == null ? bodyOf(this.doc) : parentOf(this.doc, first);
    if (parent) this.select(layerChildren(parent).filter((c) => !isLocked(this.doc, c.id)).map((c) => c.id));
  };

  setOpen = (id: number, on: boolean) => {
    const open = new Set(this.state.open);
    if (on) open.add(id);
    else open.delete(id);
    this.store.setState({ open });
  };

  /** What a property is now, as written inline or as the page computes it. */
  valueOf(id: number, prop: string): string {
    return inlineValue(this.doc, id, prop) ?? pretty(this.mirror?.style(id)?.getPropertyValue(prop).trim() ?? "");
  }

  /** Writes style declarations on layers, as one step. */
  setStyles(ids: number[], patch: StylePatch, options: { token?: string; group?: string; label?: string; edits?: boolean } = {}) {
    let doc = this.doc;
    const edits: (EditRecord | null)[] = [];
    for (const id of ids) {
      const before = Object.fromEntries(Object.keys(patch).map((p) => [p, this.valueOf(id, p)]));
      const important = Object.keys(patch).filter((p) => patch[p] != null && this.mirror?.needsImportant(id, p));
      const next = setStyle(doc, id, patch, important);
      if (next === doc) continue;
      doc = next;
      if (options.edits !== false) edits.push(...styleEdits(doc, id, before, patch, options.token));
    }
    const made = edits.filter((e): e is EditRecord => !!e);
    this.commit(options.label ?? made[0]?.summary ?? "", doc, made, undefined, options.group);
  }

  /** Binds a property to a design token on the selected layers. */
  setToken(ids: number[], props: string[], token: DesignToken) {
    const first = ids[0];
    if (first == null) return;
    const value = cssFor(token, this.mirror?.defines(first, token.name) ?? false);
    this.setStyles(ids, Object.fromEntries(props.map((p) => [p, value])), { token: token.name });
  }

  startText(id: number, textId: number | null = null) {
    const n = el(this.doc, id);
    if (!n || isLocked(this.doc, id)) return;
    const node = textId != null ? find(this.doc, textId) : undefined;
    const whole = plainText(n);
    if (node?.kind === "text" && whole == null) {
      this.store.setState({ editing: { el: id, text: node.id, value: node.value, before: node.value }, selection: [id] });
      return;
    }
    if (whole == null) return;
    this.store.setState({ editing: { el: id, text: null, value: whole, before: whole }, selection: [id] });
  }

  typeText(value: string) {
    const editing = this.state.editing;
    if (!editing) return;
    this.store.setState((s) => ({ editing: { ...editing, value }, tick: s.tick + 1 }));
    const live = editing.text != null ? this.mirror?.textNode(editing.text) : null;
    const host = this.mirror?.el(editing.el);
    if (live) {
      live.data = value;
      this.mirror?.touch(editing.text!);
    } else if (host) host.innerText = value;
  }

  endText(keep: boolean) {
    const editing = this.state.editing;
    if (!editing) return;
    this.store.setState({ editing: null });
    const host = el(this.doc, editing.el);
    if (editing.text != null) this.mirror?.touch(editing.text);
    else if (host && this.mirror?.el(editing.el)) {
      this.mirror.el(editing.el)!.textContent = "";
      this.mirror.forget(host);
    }
    if (!keep || editing.value === editing.before) {
      this.mirror?.sync(this.doc);
      this.store.setState((s) => ({ tick: s.tick + 1 }));
      return;
    }
    const doc = editing.text != null ? setText(this.doc, editing.text, editing.value) : setPlainText(this.doc, editing.el, editing.value);
    const edit = textEdit(doc, editing.el, editing.before, editing.value);
    this.commit(edit?.summary ?? "", doc, [edit], [editing.el]);
  }

  remove(ids = this.state.selection) {
    let doc = this.doc;
    ids = ids.filter((id) => el(doc, id) !== bodyOf(doc));
    const edits = ids.map((id) => deleteEdit(doc, id));
    const parent = ids[0] != null ? parentOf(doc, ids[0]) : null;
    for (const id of ids) doc = removeNode(doc, id);
    const next = parent && parent !== bodyOf(doc) && el(doc, parent.id) ? [parent.id] : [];
    this.commit(edits[0]?.summary ?? "", doc, edits, next, undefined, true);
  }

  duplicate(ids = this.state.selection) {
    const made = duplicateNodes(this.doc, ids.filter((id) => el(this.doc, id) !== bodyOf(this.doc)));
    const edits = made.ids.map((id) => createEdit(made.doc, id, "duplicated"));
    this.commit(edits[0]?.summary ?? "", made.doc, edits, made.ids, undefined, true);
  }

  copy(): string | null {
    const nodes = this.state.selection.map((id) => el(this.doc, id)).filter((n) => !!n);
    if (!nodes.length) return null;
    this.copied = nodes.map((n) => serialiseNode(n!)).join("\n");
    return this.copied;
  }

  /** Pastes after the selected layer, or at the end of the page. */
  paste(html = this.copied) {
    if (!html) return;
    const nodes = nodesFrom(html);
    const first = this.state.selection[0];
    const at = first != null ? parentOf(this.doc, first) : null;
    const parent = at ?? bodyOf(this.doc);
    if (!parent || !nodes.length) return;
    const after = first != null && at ? layerChildren(at)[layerChildren(at).findIndex((c) => c.id === first) + 1] : undefined;
    const doc = insertNodes(this.doc, parent.id, after?.id ?? null, nodes);
    const ids = nodes.filter((n) => n.kind === "el").map((n) => n.id);
    const edits = ids.map((id) => createEdit(doc, id, "pasted"));
    this.commit(edits[0]?.summary ?? "", doc, edits, ids, undefined, true);
  }

  group() {
    const ids = this.state.selection;
    if (!ids.length || sameParent(this.doc, ids) == null) return;
    const made = wrapNodes(this.doc, ids);
    if (made.id == null) return;
    const edit = groupEdit(made.doc, made.id, ids.length);
    this.commit(edit?.summary ?? "", made.doc, [edit], [made.id], undefined, true);
  }

  ungroup() {
    const id = this.state.selection.length === 1 ? this.state.selection[0]! : null;
    if (id == null) return;
    const edit = ungroupEdit(this.doc, id);
    const made = unwrapNode(this.doc, id);
    this.commit(edit?.summary ?? "", made.doc, [edit], made.ids, undefined, true);
  }

  /** Moves layers in front of `before` inside `parent`, or to its end. */
  move(ids: number[], parent: number, before: number | null) {
    const from = this.doc;
    const doc = moveNodes(from, ids, parent, before);
    const edits = ids.map((id) => moveEdit(from, doc, id));
    this.commit(edits[0]?.summary ?? "", doc, edits, ids, undefined, true);
  }

  /** Arrow keys: a positioned layer moves by pixels, a layer in the page flow trades places with its neighbour. */
  nudge(dx: number, dy: number) {
    const ids = this.state.selection;
    const first = ids[0];
    if (first == null || !this.mirror) return;
    const infos = ids.map((id) => this.mirror!.info(id));
    if (infos.every((i) => i && isFree(i))) {
      this.moveFree(ids, dx, dy, "nudge");
      return;
    }
    const parent = parentOf(this.doc, first);
    if (!parent || sameParent(this.doc, ids) == null) return;
    const list = layerChildren(parent).filter((c) => !ids.includes(c.id) || c.id === first);
    const at = list.findIndex((c) => c.id === first);
    const back = dx < 0 || dy < 0;
    const before = back ? list[at - 1] : list[at + 2];
    if (back ? at <= 0 : at >= list.length - 1) return;
    this.move(ids, parent.id, before?.id ?? null);
  }

  moveFree(ids: number[], dx: number, dy: number, group?: string) {
    this.settle(ids);
    let doc = this.doc;
    const edits: (EditRecord | null)[] = [];
    for (const id of ids) {
      const info = this.mirror?.info(id);
      if (!info) continue;
      const patch = movePatch(info, dx, dy);
      const before = Object.fromEntries(Object.keys(patch).map((p) => [p, p === "left" ? `${Math.round(info.left)}px` : p === "top" ? `${Math.round(info.top)}px` : this.valueOf(id, p)]));
      doc = setStyle(doc, id, patch);
      for (const prop of ["left", "top"]) if (patch[prop] != null) edits.push(styleEdit(doc, id, prop, before[prop]!, patch[prop]!));
    }
    this.commit(edits.find((e) => e)?.summary ?? "", doc, edits, ids, group);
  }

  resizeTo(id: number, from: Box, to: Box, handle: Handle) {
    this.settle([id]);
    const info = this.mirror?.info(id);
    if (!info) return;
    const patch = resizePatch(info, from, to, handle);
    const was = (p: string) => (p === "left" ? `${Math.round(info.left)}px` : p === "top" ? `${Math.round(info.top)}px` : this.valueOf(id, p));
    const before = Object.fromEntries(Object.keys(patch).map((p) => [p, was(p)]));
    const doc = setStyle(this.doc, id, patch);
    const edits = Object.entries(patch).filter(([p]) => p !== "flex-grow").map(([p, v]) => styleEdit(doc, id, p, before[p]!, v));
    this.commit(edits[0]?.summary ?? "", doc, edits, [id]);
  }

  /** Lines layers up: positioned ones on the selection's edges, the rest inside their parent. */
  align(how: Align) {
    const ids = this.state.selection;
    const mirror = this.mirror;
    if (!mirror || !ids.length) return;
    const infos = ids.map((id) => mirror.info(id));
    const boxes = ids.map((id) => mirror.box(id));
    if (infos.some((i) => !i) || boxes.some((b) => !b)) return;
    let doc = this.doc;
    const edits: (EditRecord | null)[] = [];
    const write = (id: number, patch: StylePatch, before: Record<string, string>) => {
      const next = setStyle(doc, id, patch);
      if (next === doc) return;
      doc = next;
      for (const [p, v] of Object.entries(patch)) edits.push(styleEdit(doc, id, p, before[p] ?? this.valueOf(id, p), v));
    };
    const free = infos.every((i) => isFree(i!));
    if (free) {
      const parentBox = ids.length === 1 ? mirror.box(parentOf(doc, ids[0]!)?.id ?? -1) : union(boxes as Box[]);
      if (!parentBox) return;
      const targets = alignBoxes(boxes as Box[], how, parentBox);
      ids.forEach((id, i) => {
        const info = infos[i]!;
        const box = boxes[i]!;
        write(id, movePatch(info, targets[i]!.left - box.left, targets[i]!.top - box.top), { left: `${Math.round(info.left)}px`, top: `${Math.round(info.top)}px` });
      });
    } else {
      ids.forEach((id, i) => {
        const patch = alignPatch(infos[i]!, how);
        if (patch) write(id, patch, {});
      });
    }
    this.commit(tr(text)("aligned"), doc, edits);
  }

  /** Whether the selection's layout has something to line up in that direction. */
  canAlign(how: Align): boolean {
    const mirror = this.mirror;
    if (!mirror) return false;
    return this.state.selection.some((id) => {
      const info = mirror.info(id);
      return !!info && (isFree(info) || alignPatch(info, how) != null);
    });
  }

  /** Even gaps: positioned layers are moved, layers in a flex row get their parent's `space-between`. */
  distribute(axis: "x" | "y") {
    const ids = this.state.selection;
    const mirror = this.mirror;
    if (!mirror || ids.length < 2) return;
    const infos = ids.map((id) => mirror.info(id));
    const boxes = ids.map((id) => mirror.box(id));
    if (infos.some((i) => !i) || boxes.some((b) => !b)) return;
    if (infos.every((i) => isFree(i!))) {
      let doc = this.doc;
      const edits: (EditRecord | null)[] = [];
      const targets = spread(boxes as Box[], axis);
      ids.forEach((id, i) => {
        const info = infos[i]!;
        const patch = movePatch(info, targets[i]!.left - boxes[i]!.left, targets[i]!.top - boxes[i]!.top);
        const next = setStyle(doc, id, patch);
        if (next === doc) return;
        doc = next;
        for (const p of ["left", "top"]) if (patch[p] != null) edits.push(styleEdit(doc, id, p, `${Math.round(p === "left" ? info.left : info.top)}px`, patch[p]!));
      });
      this.commit(tr(text)("distributed"), doc, edits);
      return;
    }
    const parent = sameParent(this.doc, ids);
    const info = infos[0]!;
    const flex = info.parentDisplay === "flex" || info.parentDisplay === "inline-flex";
    if (parent == null || !flex || (axis === "x") === info.parentDirection.startsWith("column")) return;
    this.setStyles([parent], { "justify-content": "space-between" }, { label: tr(text)("distributed") });
  }

  toggleHidden(id: number) {
    const n = el(this.doc, id);
    if (!n) return;
    const hidden = isHidden(n);
    let doc = this.doc;
    if (hidden) {
      if (attrOf(n, "hidden") != null) doc = setAttr(doc, id, "hidden", null);
      doc = setStyle(doc, id, { display: null });
    } else doc = setStyle(doc, id, { display: "none" }, this.mirror?.needsImportant(id, "display") ? ["display"] : []);
    const edit = visibilityEdit(doc, id, !hidden);
    this.commit(edit?.summary ?? "", doc, [edit]);
  }

  toggleLocked(id: number) {
    const n = el(this.doc, id);
    if (!n) return;
    const locked = attrOf(n, LOCK_ATTR) != null;
    const t = tr(text);
    this.commit(locked ? t("unlocked") : t("locked"), setAttr(this.doc, id, LOCK_ATTR, locked ? null : ""), [], locked ? undefined : this.state.selection.filter((x) => x !== id));
  }

  rename(id: number, name: string) {
    const clean = name.trim();
    this.commit(tr(text)("renamed"), setAttr(this.doc, id, NAME_ATTR, clean || null), []);
  }

  /** The edits went to the agent: what follows is a new set of edits, on a new revision. */
  sent() {
    this.base = [];
    this.store.setState((s) => ({ history: start(s.doc, tr(text)("sent"), Date.now()) }));
  }

  /** Replaces the whole design with another version of it, as one step that can be undone. */
  restore(html: string, version: number, from: string, to: string, original: boolean) {
    const doc = parseDesign(html);
    const edit = restoreEdit(doc, version, from, to, original);
    const history = push(this.state.history, { doc, label: edit.summary, edits: [edit], selection: [], at: Date.now() });
    this.store.setState({ history, editing: null });
    this.show(doc, []);
  }
}
