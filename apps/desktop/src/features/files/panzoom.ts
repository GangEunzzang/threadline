export type View = { x: number; y: number; zoom: number };

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 6;

/** Zooms by `factor` while keeping the content under `at` (viewport pixels) in place. */
export function zoomAt(v: View, factor: number, at: { x: number; y: number }): View {
  const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, v.zoom * factor));
  const k = zoom / v.zoom;
  return { zoom, x: at.x - (at.x - v.x) * k, y: at.y - (at.y - v.y) * k };
}

/** Scales content of `content` size to fit `box`, centred, never above 100%. */
export function fit(content: { width: number; height: number }, box: { width: number; height: number }, pad = 24): View {
  if (content.width <= 0 || content.height <= 0) return { x: 0, y: 0, zoom: 1 };
  const zoom = Math.min(1, (box.width - pad * 2) / content.width, (box.height - pad * 2) / content.height);
  const z = Math.max(MIN_ZOOM, zoom);
  return { zoom: z, x: (box.width - content.width * z) / 2, y: Math.max(pad, (box.height - content.height * z) / 2) };
}

/** Gives the drawing its natural size, so pan and zoom work in real pixels. */
export function sized(svg: string): string {
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
  const el = doc.documentElement;
  const box = el.getAttribute("viewBox")?.trim().split(/[\s,]+/).map(Number);
  if (el.tagName !== "svg" || !box || box.length !== 4 || box.some((n) => !Number.isFinite(n))) return svg;
  el.setAttribute("width", String(Math.ceil(box[2] ?? 0)));
  el.setAttribute("height", String(Math.ceil(box[3] ?? 0)));
  el.style.removeProperty("max-width");
  return new XMLSerializer().serializeToString(el);
}
