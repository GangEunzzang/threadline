import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent, type Ref } from "react";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import type { Editor } from "./editor";
import { baseName, isLocked, layerName } from "./model/describe";
import { dropSlot, fitView, flowOf, inside, intersects, resize, snap, toScreen, union, zoomAt, type Box, type Flow, type Guide, type Handle, type View } from "./model/geometry";
import { isFree, resizePatch } from "./model/layout";
import { layerChildren } from "./model/layers";
import { sameParent } from "./model/selection";
import { ancestors, bodyOf, contains, el, parentOf, plainText, serialise } from "./model/source";
import styles from "./Stage.module.css";

const text: Dict<"canvas" | "help" | "frame" | "editText" | "crumbs" | "page" | "cantEdit" | "cantEditHint" | "loading" | "refused"> = {
  en: {
    canvas: "Design canvas",
    help: "Click selects a layer. Drag a selected layer to move it, drag its handles to resize it, double-click text to edit it. Esc selects the layer around it, Enter the first layer inside it, Tab the next one beside it. With nothing selected, Tab leaves the canvas. Hold Space and drag to pan.",
    frame: "Design",
    editText: "Edit text",
    crumbs: "Layers around the selection",
    page: "Page",
    cantEdit: "This design can’t be edited by hand",
    cantEditHint: "Its HTML reads differently every time it loads. Ask the agent to change it in the chat instead.",
    loading: "Loading the design…",
    refused: "That layer can’t go there: HTML would close the layer around it.",
  },
  ko: {
    canvas: "디자인 캔버스",
    help: "누르면 레이어 선택. 선택한 레이어를 끌어 이동, 손잡이를 끌어 크기 조절, 글자를 두 번 눌러 수정. Esc는 바깥 레이어, Enter는 안쪽 첫 레이어, Tab은 옆 레이어. 선택이 없으면 Tab으로 캔버스를 벗어남. Space를 누른 채 끌면 화면 이동.",
    frame: "디자인",
    editText: "글자 수정",
    crumbs: "선택한 레이어의 바깥 레이어",
    page: "페이지",
    cantEdit: "이 디자인은 직접 편집할 수 없어요",
    cantEditHint: "불러올 때마다 HTML이 다르게 읽혀요. 채팅에서 에이전트에게 고쳐 달라고 하세요.",
    loading: "디자인 불러오는 중…",
    refused: "그 자리에는 넣을 수 없어요. HTML이 바깥 레이어를 닫아 버려요.",
  },
};

export const FRAME_W = 1280;
const FRAME_MIN_H = 800;
const HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const DRAG_START = 3;

export type StageHandle = { zoomBy: (factor: number) => void; fit: () => void; actual: () => void; focus: () => void; zoom: () => number };

type Drag =
  | { kind: "pan"; x: number; y: number; view: View }
  | { kind: "marquee"; x: number; y: number; hit: number | null; moved: boolean }
  | { kind: "move"; x: number; y: number; ids: number[]; hit: number | null; moved: boolean; free: boolean; boxes: Box[]; parent: number; siblings: { id: number; box: Box }[]; flow: Flow; others: Box[]; slot: number | null; line: Box | null; dx: number; dy: number }
  | { kind: "resize"; x: number; y: number; id: number; handle: Handle; box: Box; to: Box; moved: boolean };

const setBox = (node: HTMLElement | null | undefined, b: Box | null) => {
  if (!node) return;
  node.hidden = !b;
  if (!b) return;
  node.style.setProperty("--l", `${b.left}px`);
  node.style.setProperty("--t", `${b.top}px`);
  node.style.setProperty("--w", `${Math.max(0, b.width)}px`);
  node.style.setProperty("--h", `${Math.max(0, b.height)}px`);
};

/** The canvas: the design in its sandboxed frame, and on top of it everything the pointer and the keyboard do to it. */
export function Stage({ editor, title, readOnly, veiled, onZoom, ref }: { editor: Editor; title: string; readOnly?: boolean; veiled?: boolean; onZoom?: (z: number) => void; ref?: Ref<StageHandle> }) {
  const t = useT(text);
  const frame = useStore(editor.store, (s) => s.frame);
  const ready = useStore(editor.store, (s) => s.ready);
  const broken = useStore(editor.store, (s) => s.broken);
  const tick = useStore(editor.store, (s) => s.tick);
  const selection = useStore(editor.store, (s) => s.selection);
  const editing = useStore(editor.store, (s) => s.editing);
  const doc = useStore(editor.store, (s) => s.doc);
  const refused = useStore(editor.store, (s) => s.refused);
  const [heard, setHeard] = useState(0);
  useEffect(() => {
    if (refused === 0) return;
    const timer = window.setTimeout(() => setHeard(refused), 3200);
    return () => window.clearTimeout(timer);
  }, [refused]);

  const viewport = useRef<HTMLDivElement>(null);
  const world = useRef<HTMLDivElement>(null);
  const iframe = useRef<HTMLIFrameElement>(null);
  const loaded = useRef<HTMLIFrameElement | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const view = useRef<View>({ x: 0, y: 0, z: 0.5 });
  const touched = useRef(false);
  const height = useRef(FRAME_MIN_H);
  const drag = useRef<Drag | null>(null);
  const hover = useRef<number | null>(null);
  const guides = useRef<Guide[]>([]);
  const space = useRef(false);
  const raf = useRef(0);
  const last = useRef<PointerEvent | null>(null);
  const boxes = useRef(new Map<number, HTMLDivElement>());
  const parts = useRef<Record<string, HTMLDivElement | null>>({});
  const [panning, setPanning] = useState(false);

  // eslint-disable-next-line react-hooks/exhaustive-deps -- the page loads again only when the frame counter says so; edits reach it through the mirror
  const html = useMemo(() => serialise({ ...editor.doc, tail: "" }), [editor, frame]);

  const toFrame = useCallback((clientX: number, clientY: number) => {
    const r = viewport.current!.getBoundingClientRect();
    const v = view.current;
    return { x: (clientX - r.left - v.x) / v.z, y: (clientY - r.top - v.y) / v.z };
  }, []);

  const paint = useCallback(() => {
    const v = view.current;
    const w = world.current;
    if (w) {
      w.style.setProperty("--x", `${v.x}px`);
      w.style.setProperty("--y", `${v.y}px`);
      w.style.setProperty("--z", String(v.z));
      w.style.setProperty("--frame-h", `${height.current}px`);
    }
    const mirror = editor.mirror;
    const state = editor.state;
    const d = drag.current;
    const on = (id: number) => {
      const b = mirror?.box(id);
      return b ? toScreen(b, v) : null;
    };
    const picked = state.selection.map((id) => ({ id, box: on(id) }));
    for (const [id, node] of boxes.current) setBox(node, picked.find((p) => p.id === id)?.box ?? null);
    const all = picked.map((p) => p.box).filter((b): b is Box => !!b);
    const whole = all.length === 1 ? all[0]! : union(all);
    const resizing = d?.kind === "resize" && d.moved;
    setBox(parts.current.bounds, state.editing || readOnly ? null : whole);
    parts.current.bounds?.classList.toggle(styles.many ?? "", all.length > 1);
    const least = whole ? Math.min(whole.width, whole.height) : 99;
    parts.current.bounds?.classList.toggle(styles.small ?? "", least < 32);
    parts.current.bounds?.classList.toggle(styles.tiny ?? "", least < 16);
    const size = parts.current.size;
    if (size && whole) size.textContent = `${Math.round(whole.width / v.z)} × ${Math.round(whole.height / v.z)}`;
    if (size) size.hidden = !whole || (!resizing && whole.width < 60);
    const hovered = hover.current != null && !state.selection.includes(hover.current) && !d ? hover.current : null;
    const hb = hovered != null ? on(hovered) : null;
    setBox(parts.current.hover, hb);
    const tag = parts.current.tag;
    const hn = hovered != null ? el(state.doc, hovered) : undefined;
    if (tag) tag.textContent = hn ? baseName(hn) : "";

    const moving = d?.kind === "move" && d.moved ? d : null;
    const ghost = moving && !moving.free ? union(moving.boxes) : null;
    setBox(parts.current.ghost, ghost ? toScreen({ ...ghost, left: ghost.left + moving!.dx, top: ghost.top + moving!.dy }, v) : null);
    setBox(parts.current.drop, moving?.line ? toScreen(moving.line, v) : null);
    parts.current.drop?.classList.toggle(styles.dropRow ?? "", moving?.flow === "row");
    setBox(parts.current.scope, moving && !moving.free ? on(moving.parent) : null);

    const gx = guides.current.find((g) => g.axis === "x");
    const gy = guides.current.find((g) => g.axis === "y");
    setBox(parts.current.guideX, gx ? toScreen({ left: gx.at, top: gx.from, width: 0, height: gx.to - gx.from }, v) : null);
    setBox(parts.current.guideY, gy ? toScreen({ left: gy.from, top: gy.at, width: gy.to - gy.from, height: 0 }, v) : null);

    const m = d?.kind === "marquee" && d.moved && last.current ? d : null;
    if (m) {
      const r = viewport.current!.getBoundingClientRect();
      const a = { x: m.x - r.left, y: m.y - r.top };
      const b = { x: last.current!.clientX - r.left, y: last.current!.clientY - r.top };
      setBox(parts.current.marquee, { left: Math.min(a.x, b.x), top: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) });
    } else setBox(parts.current.marquee, null);

    const f = field.current;
    if (f && state.editing && mirror) {
      const host = state.editing.el;
      const cs = mirror.style(host);
      const n = el(state.doc, host);
      const whole = state.editing.text == null && n && plainText(n) != null && cs && /^(block|list-item|inline-block|table-cell|flow-root)$/.test(cs.display);
      const hb2 = mirror.box(host);
      const tb = state.editing.text != null ? mirror.textBox(state.editing.text) : hb2 ? textBoxOf(mirror.el(host)!) : null;
      let b: Box | null = null;
      if (whole && hb2 && cs) {
        const px = (s: string) => parseFloat(s) || 0;
        b = { left: hb2.left + px(cs.borderLeftWidth) + px(cs.paddingLeft), top: hb2.top + px(cs.borderTopWidth) + px(cs.paddingTop), width: hb2.width - px(cs.borderLeftWidth) - px(cs.borderRightWidth) - px(cs.paddingLeft) - px(cs.paddingRight), height: hb2.height - px(cs.borderTopWidth) - px(cs.borderBottomWidth) - px(cs.paddingTop) - px(cs.paddingBottom) };
      } else if (tb && tb.width + tb.height > 0) b = { ...tb, width: tb.width + 12 };
      else if (hb2) b = { left: hb2.left + hb2.width / 2 - 6, top: hb2.top + hb2.height / 2 - 10, width: 12, height: 20 };
      setBox(f, b);
      f.classList.toggle(styles.fieldLine ?? "", !whole);
      if (cs) {
        f.style.setProperty("--f-family", cs.fontFamily);
        f.style.setProperty("--f-size", cs.fontSize);
        f.style.setProperty("--f-weight", cs.fontWeight);
        f.style.setProperty("--f-style", cs.fontStyle);
        f.style.setProperty("--f-line", cs.lineHeight);
        f.style.setProperty("--f-space", cs.letterSpacing);
        f.style.setProperty("--f-align", whole ? cs.textAlign : "left");
        f.style.setProperty("--f-transform", cs.textTransform);
      }
    }
  }, [editor, readOnly]);

  const setView = useCallback(
    (next: View) => {
      view.current = next;
      onZoom?.(next.z);
      paint();
    },
    [onZoom, paint],
  );

  const fit = useCallback(() => {
    const box = viewport.current;
    if (!box) return;
    touched.current = false;
    setView(fitView(FRAME_W, height.current, box.clientWidth, box.clientHeight, 40, 12));
  }, [setView]);

  const zoomBy = useCallback(
    (factor: number) => {
      const box = viewport.current;
      if (!box) return;
      touched.current = true;
      setView(zoomAt(view.current, factor, box.clientWidth / 2, box.clientHeight / 2));
    },
    [setView],
  );

  useImperativeHandle(ref, () => ({
    zoomBy,
    fit,
    actual: () => {
      const box = viewport.current;
      if (!box) return;
      touched.current = true;
      setView(zoomAt(view.current, 1 / view.current.z, box.clientWidth / 2, box.clientHeight / 2));
    },
    focus: () => viewport.current?.focus(),
    zoom: () => view.current.z,
  }));

  const measure = useCallback(() => {
    const page = iframe.current?.contentDocument;
    if (!page?.documentElement) return;
    const tall = Math.max(FRAME_MIN_H, page.documentElement.scrollHeight, page.body?.scrollHeight ?? 0);
    if (tall !== height.current) {
      height.current = tall;
      if (!touched.current) fit();
    }
  }, [fit]);

  const onLoad = useCallback(() => {
    const page = iframe.current?.contentDocument;
    if (!page) return;
    loaded.current = iframe.current;
    height.current = FRAME_MIN_H;
    world.current?.style.setProperty("--frame-h", `${FRAME_MIN_H}px`);
    editor.attach(page);
    measure();
    if (!touched.current) fit();
    paint();
  }, [editor, fit, measure, paint]);

  // A frame that finished loading before this effect ran (WebKit does that) is taken again, since the cleanup before it let go of the page.
  useEffect(() => {
    if (loaded.current && loaded.current === iframe.current && !editor.mirror) onLoad();
    return () => editor.detach();
  }, [editor, frame, onLoad]);

  useLayoutEffect(() => {
    measure();
    paint();
  }, [tick, selection, editing, ready, measure, paint]);

  useEffect(() => {
    const box = viewport.current;
    const first = selection[0];
    const b = first != null ? editor.mirror?.box(first) : null;
    if (!box || !b || drag.current) return;
    const s = toScreen(b, view.current);
    const out = s.left > box.clientWidth - 24 || s.top > box.clientHeight - 24 || s.left + s.width < 24 || s.top + s.height < 24;
    if (!out) return;
    touched.current = true;
    setView({ ...view.current, x: view.current.x + box.clientWidth / 2 - (s.left + s.width / 2), y: view.current.y + Math.min(box.clientHeight / 2 - (s.top + s.height / 2), box.clientHeight * 0.3 - s.top) });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- a layer picked in the list comes into view once, when the selection changes
  }, [selection]);

  useEffect(() => {
    const box = viewport.current;
    if (!box) return;
    const observer = new ResizeObserver(() => (touched.current ? paint() : fit()));
    observer.observe(box);
    return () => observer.disconnect();
  }, [fit, paint]);

  useEffect(() => {
    const box = viewport.current;
    if (!box) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      touched.current = true;
      const r = box.getBoundingClientRect();
      const v = view.current;
      if (e.ctrlKey || e.metaKey) setView(zoomAt(v, Math.exp(-Math.max(-40, Math.min(40, e.deltaY)) * 0.01), e.clientX - r.left, e.clientY - r.top));
      else setView({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY });
    };
    box.addEventListener("wheel", onWheel, { passive: false });
    return () => box.removeEventListener("wheel", onWheel);
  }, [setView]);

  useEffect(() => {
    if (editing) field.current?.focus();
  }, [editing?.el, editing?.text]); // eslint-disable-line react-hooks/exhaustive-deps -- focus once per edit, not on every keystroke

  const hitAt = (clientX: number, clientY: number): number | null => {
    const mirror = editor.mirror;
    if (!mirror) return null;
    const p = toFrame(clientX, clientY);
    if (p.x < 0 || p.y < 0 || p.x > FRAME_W || p.y > height.current) return null;
    const body = bodyOf(editor.doc);
    for (const id of mirror.hits(p.x, p.y)) {
      const n = el(editor.doc, id);
      if (!n || n === body || n.tag === "html" || isLocked(editor.doc, id)) continue;
      return id;
    }
    return null;
  };

  const startMove = (e: ReactPointerEvent, hit: number | null): Drag | null => {
    const mirror = editor.mirror!;
    const ids = editor.state.selection;
    const parent = sameParent(editor.doc, ids);
    const got = ids.map((id) => mirror.box(id));
    if (parent == null || got.some((b) => !b)) return null;
    const infos = ids.map((id) => mirror.info(id));
    const free = infos.every((i) => i && isFree(i));
    const parentNode = el(editor.doc, parent)!;
    const kids = layerChildren(parentNode).map((c) => ({ id: c.id, box: mirror.box(c.id), info: mirror.info(c.id) })).filter((c): c is { id: number; box: Box; info: NonNullable<ReturnType<typeof mirror.info>> } => !!c.box && !!c.info && !isFree(c.info));
    const ps = mirror.style(parent);
    const declared: Flow | undefined = ps && /flex/.test(ps.display) && !/wrap/.test(ps.flexWrap) ? (ps.flexDirection.startsWith("column") ? "column" : "row") : undefined;
    const parentBox = mirror.box(parent);
    const others = [...layerChildren(parentNode).filter((c) => !ids.includes(c.id)).map((c) => mirror.box(c.id)), parentBox].filter((b): b is Box => !!b);
    return { kind: "move", x: e.clientX, y: e.clientY, ids, hit, moved: false, free, boxes: got as Box[], parent, siblings: kids.filter((k) => !ids.includes(k.id)), flow: flowOf(kids.map((k) => k.box), declared), others, slot: null, line: null, dx: 0, dy: 0 };
  };

  const frameStep = () => {
    raf.current = 0;
    const e = last.current;
    const d = drag.current;
    if (!e) return;
    const mirror = editor.mirror;
    if (!d) {
      const hit = readOnly || editor.state.editing ? null : hitAt(e.clientX, e.clientY);
      if (hit !== hover.current) {
        hover.current = hit;
        paint();
      }
      return;
    }
    const z = view.current.z;
    const moved = Math.hypot(e.clientX - d.x, e.clientY - d.y) >= DRAG_START;
    if (d.kind === "pan") {
      touched.current = true;
      setView({ ...d.view, x: d.view.x + e.clientX - d.x, y: d.view.y + e.clientY - d.y });
      return;
    }
    if (!d.moved && !moved) return;
    d.moved = true;
    if (d.kind === "move" && mirror) {
      let dx = (e.clientX - d.x) / z;
      let dy = (e.clientY - d.y) / z;
      if (d.free) {
        const start = union(d.boxes)!;
        const hit = e.altKey ? { dx: 0, dy: 0, guides: [] } : snap({ ...start, left: start.left + dx, top: start.top + dy }, d.others, 5 / z);
        dx += hit.dx;
        dy += hit.dy;
        guides.current = hit.guides;
        for (const id of d.ids) {
          mirror.el(id)?.style.setProperty("translate", `${dx}px ${dy}px`);
          mirror.touch(id);
        }
      }
      d.dx = dx;
      d.dy = dy;
      if (!d.free) {
        const p = toFrame(e.clientX, e.clientY);
        const slot = dropSlot(p.x, p.y, d.siblings.map((s) => s.box), d.flow);
        d.slot = slot?.index ?? null;
        d.line = slot?.line ?? null;
      }
    } else if (d.kind === "resize" && mirror) {
      d.to = resize(d.box, d.handle, (e.clientX - d.x) / z, (e.clientY - d.y) / z, e.shiftKey);
      const info = mirror.info(d.id);
      const live = mirror.el(d.id);
      if (info && live) {
        for (const [p, v] of Object.entries(resizePatch(info, d.box, d.to, d.handle))) if (v != null) live.style.setProperty(p, v);
        mirror.touch(d.id);
      }
      measure();
    }
    paint();
  };

  const schedule = (e: PointerEvent) => {
    last.current = e;
    if (!raf.current) raf.current = requestAnimationFrame(frameStep);
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("textarea, button")) return;
    viewport.current?.focus({ preventScroll: true });
    if (editor.state.editing) editor.endText(true);
    if (e.button === 1 || (e.button === 0 && space.current) || readOnly) {
      if (e.button > 1) return;
      drag.current = { kind: "pan", x: e.clientX, y: e.clientY, view: view.current };
      setPanning(true);
    } else if (e.button !== 0 || !editor.mirror) return;
    else {
      const handle = (e.target as HTMLElement).dataset.handle as Handle | undefined;
      const only = editor.state.selection.length === 1 ? editor.state.selection[0]! : null;
      const box = only != null ? editor.mirror.box(only) : null;
      const hit = hitAt(e.clientX, e.clientY);
      if (handle && only != null && box) drag.current = { kind: "resize", x: e.clientX, y: e.clientY, id: only, handle, box, to: box, moved: false };
      else if (e.shiftKey) {
        if (hit != null) editor.toggleSelect(hit);
        return;
      } else {
        const sel = editor.state.selection;
        const within = hit != null && sel.some((id) => id === hit || contains(editor.doc, id, hit));
        drag.current = (within ? startMove(e, hit) : null) ?? { kind: "marquee", x: e.clientX, y: e.clientY, hit, moved: false };
      }
    }
    hover.current = null;
    last.current = e.nativeEvent;
    e.currentTarget.setPointerCapture(e.pointerId);
    e.preventDefault();
    paint();
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    if (raf.current) {
      cancelAnimationFrame(raf.current);
      last.current = e.nativeEvent;
      frameStep();
    }
    drag.current = null;
    guides.current = [];
    setPanning(false);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    const mirror = editor.mirror;
    if (d.kind === "marquee") {
      if (!d.moved) editor.select(d.hit != null ? [d.hit] : []);
      else if (mirror) {
        const a = toFrame(d.x, d.y);
        const b = toFrame(e.clientX, e.clientY);
        const area: Box = { left: Math.min(a.x, b.x), top: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) };
        let scope = bodyOf(editor.doc);
        for (;;) {
          const deeper = scope && layerChildren(scope).find((c) => layerChildren(c).length > 0 && inside(area, mirror.box(c.id) ?? { left: 0, top: 0, width: 0, height: 0 }));
          if (!deeper) break;
          scope = deeper;
        }
        const found = scope ? layerChildren(scope).filter((c) => !isLocked(editor.doc, c.id) && intersects(mirror.box(c.id) ?? { left: -1, top: -1, width: 0, height: 0 }, area)) : [];
        editor.select(found.map((c) => c.id));
      }
    } else if (d.kind === "move") {
      if (!d.moved) {
        if (d.hit != null && !editor.state.selection.includes(d.hit)) editor.select([d.hit]);
      } else if (d.free) editor.moveFree(d.ids, d.dx, d.dy);
      else if (d.slot != null) editor.move(d.ids, d.parent, d.siblings[d.slot]?.id ?? null);
    } else if (d.kind === "resize" && d.moved) editor.resizeTo(d.id, d.box, d.to, d.handle);
    paint();
  };

  const onDoubleClick = (e: React.MouseEvent) => {
    if (readOnly || !editor.mirror || (e.target as HTMLElement).closest("textarea, button")) return;
    const hit = hitAt(e.clientX, e.clientY);
    if (hit == null) return;
    const p = toFrame(e.clientX, e.clientY);
    const n = el(editor.doc, hit);
    if (n && plainText(n) != null && plainText(n)!.trim() !== "") editor.startText(hit);
    else {
      const textId = editor.mirror.textIdAt(p.x, p.y);
      if (textId != null && parentOf(editor.doc, textId)?.id === hit) editor.startText(hit, textId);
      else editor.select([hit]);
    }
  };

  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("textarea, input, select")) return;
    if (e.code === "Space" && !e.repeat) {
      space.current = true;
      setPanning(true);
      e.preventDefault();
    }
  };

  const onKeyUp = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.code === "Space") {
      space.current = false;
      if (drag.current?.kind !== "pan") setPanning(false);
    }
  };

  const first = selection[0];
  const crumbs = first != null && el(doc, first) ? [...ancestors(doc, first).reverse(), el(doc, first)!] : [];

  return (
    <div className={styles.stage}>
      <div
        ref={viewport}
        className={`${styles.viewport} ${panning ? styles.panning : ""}`}
        tabIndex={0}
        role="application"
        aria-label={t("canvas")}
        aria-describedby="design-canvas-help"
        data-design-stage
        onPointerDown={onPointerDown}
        onPointerMove={(e) => schedule(e.nativeEvent)}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onPointerLeave={() => {
          if (drag.current) return;
          hover.current = null;
          last.current = null;
          paint();
        }}
        onDoubleClick={onDoubleClick}
        onKeyDown={onKeyDown}
        onKeyUp={onKeyUp}
      >
        <span id="design-canvas-help" className="tl-sr-only">
          {t("help")}
        </span>
        <div ref={world} className={styles.world}>
          <span className={styles.frameName}>{title}</span>
          <iframe key={frame} ref={iframe} className={`${styles.frame} ${veiled ? styles.veiled : ""}`} srcDoc={html} sandbox="allow-same-origin" title={`${t("frame")}: ${title}`} tabIndex={-1} onLoad={onLoad} />
          {editing && (
            <textarea
              ref={field}
              className={styles.field}
              aria-label={t("editText")}
              value={editing.value}
              spellCheck={false}
              rows={1}
              onChange={(e) => editor.typeText(e.target.value)}
              onBlur={() => editor.endText(true)}
              onKeyDown={(e) => {
                e.stopPropagation();
                if (e.nativeEvent.isComposing || e.keyCode === 229) return;
                if (e.key === "Escape") {
                  e.preventDefault();
                  editor.endText(false);
                  viewport.current?.focus();
                } else if (e.key === "Enter" && (!e.shiftKey || editing.text != null)) {
                  e.preventDefault();
                  editor.endText(true);
                  viewport.current?.focus();
                }
              }}
            />
          )}
        </div>
        {!readOnly && (
          <div className={styles.overlay} aria-hidden>
            <div ref={(n) => void (parts.current.scope = n)} className={styles.scope} hidden />
            <div ref={(n) => void (parts.current.hover = n)} className={styles.hover} hidden>
              <span ref={(n) => void (parts.current.tag = n as HTMLDivElement | null)} className={styles.tag} />
            </div>
            {selection.map((id) => (
              <div
                key={id}
                ref={(n) => {
                  if (n) boxes.current.set(id, n);
                  else boxes.current.delete(id);
                }}
                className={styles.selected}
                hidden
              />
            ))}
            <div ref={(n) => void (parts.current.bounds = n)} className={styles.bounds} hidden>
              {selection.length === 1 && HANDLES.map((h) => <span key={h} data-handle={h} className={`${styles.handle} ${styles[`h_${h}`] ?? ""}`} />)}
              <span ref={(n) => void (parts.current.size = n as HTMLDivElement | null)} className={styles.size} hidden />
            </div>
            <div ref={(n) => void (parts.current.ghost = n)} className={styles.ghost} hidden />
            <div ref={(n) => void (parts.current.drop = n)} className={styles.drop} hidden />
            <div ref={(n) => void (parts.current.guideX = n)} className={styles.guideX} hidden />
            <div ref={(n) => void (parts.current.guideY = n)} className={styles.guideY} hidden />
            <div ref={(n) => void (parts.current.marquee = n)} className={styles.marquee} hidden />
          </div>
        )}
        {!ready && !broken && <p className={styles.note}>{t("loading")}</p>}
        {refused > heard && (
          <p className={styles.refused} role="status">
            {t("refused")}
          </p>
        )}
        {broken && (
          <div className={styles.broken} role="alert">
            <strong>{t("cantEdit")}</strong>
            <span>{t("cantEditHint")}</span>
          </div>
        )}
      </div>
      {!readOnly && (
        <nav className={styles.crumbs} aria-label={t("crumbs")}>
          <button className={styles.crumb} onClick={() => editor.select([])} aria-current={crumbs.length === 0 ? "true" : undefined}>
            {t("page")}
          </button>
          {crumbs
            .filter((n) => n.tag !== "body")
            .map((n) => (
              <span key={n.id} className={styles.crumbItem}>
                <span className={styles.crumbSep} aria-hidden>
                  ›
                </span>
                <button className={styles.crumb} title={layerName(n)} onClick={() => editor.select([n.id])} aria-current={n.id === first ? "true" : undefined}>
                  {baseName(n)}
                </button>
              </span>
            ))}
        </nav>
      )}
    </div>
  );
}

function textBoxOf(host: HTMLElement): Box | null {
  const range = host.ownerDocument.createRange();
  range.selectNodeContents(host);
  const r = range.getBoundingClientRect();
  return r.width + r.height > 0 ? { left: r.left, top: r.top, width: r.width, height: r.height } : null;
}
