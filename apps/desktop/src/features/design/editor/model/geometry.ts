export type Box = { left: number; top: number; width: number; height: number };
export type Guide = { axis: "x" | "y"; at: number; from: number; to: number };

export const right = (b: Box) => b.left + b.width;
export const bottom = (b: Box) => b.top + b.height;

export function union(boxes: Box[]): Box | null {
  if (!boxes.length) return null;
  const left = Math.min(...boxes.map((b) => b.left));
  const top = Math.min(...boxes.map((b) => b.top));
  return { left, top, width: Math.max(...boxes.map(right)) - left, height: Math.max(...boxes.map(bottom)) - top };
}

export const intersects = (a: Box, b: Box) => a.left < right(b) && right(a) > b.left && a.top < bottom(b) && bottom(a) > b.top;
export const inside = (inner: Box, outer: Box) => inner.left >= outer.left && inner.top >= outer.top && right(inner) <= right(outer) && bottom(inner) <= bottom(outer);

const lines = (b: Box, axis: "x" | "y") => (axis === "x" ? [b.left, b.left + b.width / 2, right(b)] : [b.top, b.top + b.height / 2, bottom(b)]);

/** Nudges a moving box onto the edges and centres of the boxes around it, and says which lines it met. */
export function snap(moving: Box, others: Box[], threshold: number): { dx: number; dy: number; guides: Guide[] } {
  const guides: Guide[] = [];
  const one = (axis: "x" | "y") => {
    let best = threshold + 1;
    let delta = 0;
    let hit: { at: number; other: Box } | null = null;
    for (const o of others) {
      for (const a of lines(moving, axis)) {
        for (const b of lines(o, axis)) {
          const d = b - a;
          if (Math.abs(d) < Math.abs(best)) {
            best = d;
            delta = d;
            hit = { at: b, other: o };
          }
        }
      }
    }
    if (!hit || Math.abs(best) > threshold) return 0;
    const moved = axis === "x" ? { ...moving, left: moving.left + delta } : { ...moving, top: moving.top + delta };
    const span = union([moved, hit.other])!;
    guides.push(axis === "x" ? { axis, at: hit.at, from: span.top, to: bottom(span) } : { axis, at: hit.at, from: span.left, to: right(span) });
    return delta;
  };
  const dx = one("x");
  const dy = one("y");
  return { dx, dy, guides };
}

export type Flow = "row" | "column";

/** Which way siblings run, from how their boxes sit: side by side or stacked. */
export function flowOf(boxes: Box[], declared?: Flow): Flow {
  if (declared) return declared;
  if (boxes.length < 2) return "column";
  let side = 0;
  for (let i = 1; i < boxes.length; i++) if (boxes[i]!.left >= right(boxes[i - 1]!) - 1 && boxes[i]!.top < bottom(boxes[i - 1]!) - 1) side++;
  return side >= (boxes.length - 1) / 2 ? "row" : "column";
}

/** The sibling a dragged layer would land in front of (`boxes.length` for the end), and the line to draw there. */
export function dropSlot(x: number, y: number, boxes: Box[], flow: Flow): { index: number; line: Box } | null {
  if (!boxes.length) return null;
  let nearest = 0;
  let best = Infinity;
  boxes.forEach((b, i) => {
    const dx = Math.max(b.left - x, 0, x - right(b));
    const dy = Math.max(b.top - y, 0, y - bottom(b));
    const d = dx * dx + dy * dy;
    if (d < best) [best, nearest] = [d, i];
  });
  const b = boxes[nearest]!;
  const after = flow === "row" ? x > b.left + b.width / 2 : y > b.top + b.height / 2;
  const index = nearest + (after ? 1 : 0);
  const line: Box = flow === "row" ? { left: after ? right(b) : b.left, top: b.top, width: 0, height: b.height } : { left: b.left, top: after ? bottom(b) : b.top, width: b.width, height: 0 };
  return { index, line };
}

export type Handle = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

/** The box a resize handle gives when dragged by (dx, dy); never smaller than `min`. */
export function resize(box: Box, handle: Handle, dx: number, dy: number, keepRatio = false, min = 4): Box {
  let { left, top, width, height } = box;
  if (handle.includes("e")) width = Math.max(min, box.width + dx);
  if (handle.includes("w")) {
    width = Math.max(min, box.width - dx);
    left = right(box) - width;
  }
  if (handle.includes("s")) height = Math.max(min, box.height + dy);
  if (handle.includes("n")) {
    height = Math.max(min, box.height - dy);
    top = bottom(box) - height;
  }
  if (keepRatio && handle.length === 2 && box.width > 0 && box.height > 0) {
    const ratio = box.width / box.height;
    if (width / height > ratio) height = width / ratio;
    else width = height * ratio;
    if (handle.includes("w")) left = right(box) - width;
    if (handle.includes("n")) top = bottom(box) - height;
  }
  return { left, top, width, height };
}

export type Align = "left" | "center" | "right" | "top" | "middle" | "bottom";

/** Where each box goes to line up on one edge or centre of `frame`. */
export function align(boxes: Box[], how: Align, frame: Box): { left: number; top: number }[] {
  return boxes.map((b) => {
    switch (how) {
      case "left": return { left: frame.left, top: b.top };
      case "center": return { left: frame.left + (frame.width - b.width) / 2, top: b.top };
      case "right": return { left: right(frame) - b.width, top: b.top };
      case "top": return { left: b.left, top: frame.top };
      case "middle": return { left: b.left, top: frame.top + (frame.height - b.height) / 2 };
      default: return { left: b.left, top: bottom(frame) - b.height };
    }
  });
}

/** Even gaps between boxes along one axis, the outermost two staying put. */
export function distribute(boxes: Box[], axis: "x" | "y"): { left: number; top: number }[] {
  if (boxes.length < 3) return boxes.map((b) => ({ left: b.left, top: b.top }));
  const size = (b: Box) => (axis === "x" ? b.width : b.height);
  const start = (b: Box) => (axis === "x" ? b.left : b.top);
  const order = boxes.map((b, i) => ({ b, i })).sort((p, q) => start(p.b) - start(q.b));
  const first = order[0]!.b;
  const last = order[order.length - 1]!.b;
  const free = start(last) + size(last) - start(first) - order.reduce((n, p) => n + size(p.b), 0);
  const gap = free / (order.length - 1);
  const out = boxes.map((b) => ({ left: b.left, top: b.top }));
  let at = start(first);
  for (const p of order) {
    if (axis === "x") out[p.i]!.left = at;
    else out[p.i]!.top = at;
    at += size(p.b) + gap;
  }
  return out;
}

export type View = { x: number; y: number; z: number };
export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;
export const clampZoom = (z: number) => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

export function zoomAt(v: View, factor: number, px: number, py: number): View {
  const z = clampZoom(v.z * factor);
  const k = z / v.z;
  return { z, x: px - (px - v.x) * k, y: py - (py - v.y) * k };
}

/** The view that shows a frame across the canvas with a margin, never larger than actual size. A page taller than the canvas starts at its top. */
export function fitView(frameW: number, frameH: number, width: number, height: number, margin = 48, top = 0): View {
  const z = clampZoom(Math.min((width - margin * 2) / frameW, 1));
  const room = height - frameH * z;
  return { z, x: (width - frameW * z) / 2, y: room >= (margin + top) * 2 ? room / 2 : margin + top };
}

/** A box in the frame's own pixels, as it sits on screen. */
export const toScreen = (b: Box, v: View): Box => ({ left: v.x + b.left * v.z, top: v.y + b.top * v.z, width: b.width * v.z, height: b.height * v.z });
